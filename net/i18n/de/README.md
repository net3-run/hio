[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

Gemeinsame Grundlage des hio-Netzwerkstapels. Sie bündelt die von allen Transport-Backends gemeinsam genutzten Komponenten in einer Ebene: die In-situ-Analyse von Adressliteralen, pro Kern träge erzeugte Pufferpools, einen Builder für Socket-Optionen sowie lineare Socket-Handles, die noch von keinem Kern übernommen wurden.

Die Schnittstellen sind für Ereignisschleifen mit jeweils einem Kern ausgelegt. `NetCore<D>` hält einen Treiber und einen Pufferpool, `Unbound<D>` steht für einen konfigurierten, aber noch nicht registrierten Socket, und `ToSockAddr` analysiert ausschließlich numerische Adressen, ohne DNS-Abfragen durchzuführen.

## Kernmerkmale

- Adressanalyse ohne Allokationen: `to_sock_addr` und `first_sock_addr` von `ToSockAddr` wandeln Text direkt in einen `SocketAddr` um, ohne Namensauflösung. `SingleAddrIter` speichert das Ergebnis in einem `Option<SocketAddr>` auf dem Stack; `size_hint`, `count` und `ExactSizeIterator::len` werden sämtlich aus diesem einen Feld abgeleitet. Implementiert für `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` und `&T`; ungültiger Text führt zu `NetError::InvalidAddr`, eine leere Quelle zu `NetError::EmptyAddr`.
- Träge Pufferpools: `NetBufPool<D>` verwendet zwei `OnceCell`, um den treiberverwalteten Pool und den lokalen Arena-Pool getrennt zu speichern. `NetBufPool::new` und `NetCore::new` legen lediglich leere Speicherplätze an und allozieren keine Puffer; erst der erste Aufruf von `driver_pool` fordert den Pool über `NetDriver::buf_pool_new` an. Ein Fehlschlag wird nicht zwischengespeichert, sodass der nächste Aufruf es erneut versucht. `local_pool` erstellt den Pool erst beim ersten Aufruf mit `BufPool::with_cfg`. `alloc(size)` wählt die kleinste `SizeClass`, die `size` aufnehmen kann; `alloc_class(class)` verwendet direkt die angegebene Größenklasse.
- Rückgewinnungs-Hook mit 1 Hz: Befindet sich der lokale Pool bei seiner Erstellung bereits in einem `hio_exec::CoreContext`, registriert er sich über `hio_exec::try_register_reclaim` als `ReclaimHook`. Der sekündliche Rückgewinnungs-Tick des Executors ruft anschließend `on_reclaim` auf, um freie Arenas freizugeben. `is_reclaim_registered` meldet das Ergebnis der Registrierung; außerhalb des Kontexts bleibt der Pool unregistriert und kann bereits vor dem Start der Schleife erstellt werden. `trim_idle_rss(now_ns)` löst bei einem bereits vorhandenen Pool manuell denselben Rückgewinnungsvorgang aus; nicht erstellte Pools werden dadurch nicht erzeugt. Beim Zerstören von `NetBufPool` wird der Hook abgemeldet.
- Lineare ungebundene Handles: `Unbound<D>` kapselt `NetDriver::UnboundSock`, speichert `Domain` und `SockType` und wird als Wert zwischen Threads verschoben. `adopt` konsumiert das Handle und ruft auf dem Zielkern `NetDriver::sock_adopt` auf, sodass derselbe Deskriptor nicht zweimal registriert werden kann. `SockOpt` ist ein kopierbarer Builder für `SockCfg` und stellt `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` sowie `with_v6_only` bereit. `NetCore<D>` teilt Treiber und Pool über zwei `Rc`; `clone` erhöht lediglich die Referenzzähler.
- Geringe Kopplung und keine Threadsynchronisation: Neben `thiserror` hängt das Crate ausschließlich von `hio_trait`, `hio_buf` und `hio_exec` ab, nicht jedoch von `hio_sync`, `hio_dns` oder Protokoll-Crates. `NetBufPool` bleibt durch `PhantomData<*mut ()>` `!Send + !Sync`; `NetCore<D>` erbt dieselbe Einschränkung über das enthaltene `Rc<NetBufPool<D>>`. Zwischen Threads wird ausschließlich der Besitz von `Unbound<D>` übertragen. Der interne Zustand des Pools wird mit `Rc`, `Cell` und `RefCell` verwaltet, ganz ohne atomare Operationen und Sperren.

## Modulstruktur

- `src/lib.rs`: Moduldeklarationen, Dokumentation auf Crate-Ebene, globale Lint-Vorgaben und Re-Exports im Crate-Stamm.
- `src/error.rs`: Fehlervarianten von `NetError`, der Alias `Result<T>` und die Umwandlung in `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` und sämtliche Implementierungen für Adressquellen.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` und `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` und `NetCore<D>`.
- `examples/net_base.rs`: Vollständige Demonstration der Adressanalyse, trägen Pufferpools und ungebundenen Sockets.

## Anwendungsbeispiel

Das folgende vollständige, ausführbare Beispiel entspricht `examples/net_base.rs`:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Hintergrund des Designs

`ToSocketAddrs` aus der Standardbibliothek übergibt Text an die Namensauflösung, kann dabei allozieren oder blockieren und verbindet numerische Analyse und Namensauflösung auf demselben Pfad. `hio_net` übernimmt ausschließlich numerische Adressen: Text wird direkt an `SocketAddr::parse` übergeben, während Domainnamen der übergeordneten Schicht `hio_dns` überlassen bleiben. `ToSockAddr` vereinheitlicht mithilfe eines Traits Quellen wie Text, `SocketAddr`, Tupel aus Adresse und Port sowie Arrays, sodass Protokollcode nicht unterscheiden muss, welche Form der Aufrufer übergibt. `SingleAddrIter` ermöglicht auch die Rückgabe eines einzelnen Ergebnisses als Iterator, ohne Boxen oder die Allokation eines `Vec`.

Die Wahl des Pufferpools hängt davon ab, ob Verbindungen tatsächlich verwalteten Empfang nutzen. Programme, die lediglich über gewöhnliche Sockets senden und empfangen, benötigen keinen Treiberpool; Programme mit nur geringem Protokoll-Parsing benötigen auch keine großen Arenas. Zwei `OnceCell` verschieben die Erstellung bis zur ersten Entleihung. `NetBufPool::new` verursacht selbst keine Heap-Allokationen, und `NetCore::new` alloziert lediglich ein `Rc` für das gemeinsam genutzte Handle. Ein Fehlschlag von `driver_pool` wird nicht in den Speicherplatz geschrieben, damit ein vorübergehender Fehler den Pool nicht dauerhaft unbrauchbar macht. Der Treiberpool wird vom Backend mit einer festen Anzahl von Blöcken alloziert, während der lokale Pool Arenas nach Größenklassen abbildet. Da sie unterschiedlichen Zwecken dienen, führt die Verwendung des einen nicht zur Erstellung des anderen.

Arenas wachsen bei Lastspitzen; nach deren Ende belegen freie Blöcke weiterhin eingeblendete Seiten. Da jeder Kern bereits über den Rückgewinnungs-Tick des Executors verfügt, muss sich der Pool lediglich als `ReclaimHook` registrieren und benötigt weder einen eigenen Timer noch einen Hintergrundthread. Eine Granularität von einer Sekunde reicht aus, um freien Speicher zurückzugewinnen, ohne dass die Rückgewinnung selbst zur Belastung wird. Die Rückgewinnung ist an den Executor statt an den Pool gebunden: Die Erkennung von Leerlauf greift auf eine einheitliche Zeitquelle zu, und der Pool selbst muss weder einen Timer besitzen noch annehmen, dass er sich in einer laufenden Schleife befindet.

Ein Socket-Deskriptor darf nur einmal registriert werden. `Unbound` verankert diese Einschränkung mit dem konsumierenden `adopt` im Typsystem: Das Handle wird als Wert übergeben und existiert nach der Übernahme nicht mehr. Der Poolzustand gehört zu einem einzelnen Kern; `!Send + !Sync` bei `NetBufPool` macht die gemeinsame Nutzung über Thread-Grenzen hinweg zu einem Kompilierfehler. Zwischen Kernen wird ausschließlich `Unbound` verschoben, dessen rohes Handle `Send` ist. So sind weder atomare Zähler noch Sperren erforderlich; die Korrektheit wird durch Ownership statt durch Synchronisationsprimitive gewährleistet.
