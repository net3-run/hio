# hio

Runtime asincron, cu un fir pe nucleu și consum redus de memorie, proiectat special pentru motoare de stocare și transport de rețea pe multiple căi.

Fiecare nucleu de execuție rulează independent propriul buclă de evenimente și propriul bazin de memorie; pe calea fierbinte, operațiile atomice și concurența pe blocări sunt eliminate, iar după recurgerea vârfurilor de concurență ridicată, memoria fizică liberă este returnată automat către sistemul de operare.

## Evaluare a performanței

Compilare nativă pe 11 mașini reale, comparat pe aceeași mașină cu `tokio`, `smol`, `compio`, `monoio` și diverse biblioteci de canale, cozi și buffer de octeți, acoperind Linux (x86_64, aarch64), macOS și Windows, cu un total de 103 scenarii comparabile. Factorul mediu geometric de accelerare pentru toate scenariile este ×1,4 (valori mai mari de 1 indică că hio este mai rapid):

| Platformă | Nr. gazde | Media geometrică a accelerării |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitivele de sincronizare (×6,6), rezolvarea numelor de domeniu (×4,4), temporizatoarele (×3,8), semnalele (×3) și derivarea de sarcini (×2,6) dețin un avans, canalele, rețeaua și clientul de cereri au egalat nivelul de referință (×1), doar tabelul de sloturi (×0,7) rămâne în urmă; elementele de îmbunătățire sunt documentate în [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Rezumatul pe categorii, comparația pe fiecare scenă și detaliile pe extensii se găsesc în [raportul de evaluare](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Caracteristici principale

- Programare pe un singur nucleu: antet de sarcină cu contor părtinitor de 56 de octeți, inel fix de pregătire de 2 KB cu listă înlănțuită intruzivă de depășire, roată temporală ierarhică cu bitmap de 4 KB, memorie rezidentă pe un singur nucleu sub 64 KB, zero instrucțiuni atomice pe calea fierbinte.
- Reclamare elastică a paginilor fizice: o tablă de sloturi cu biți pe două niveluri și `PagedGenSlab` cu discriminare zero, combinate cu o limită inferioară monotonă a generațiilor pentru a preveni lovituri false; un rezervor de buffer aliniat la pagini, pe cinci trepte, restituie automat memoria fizică în funcție de praguri glisate; împreună cu crate-ul independent `hio_idle`, pe Linux 20.000 de conexiuni TCP inactivate au o alocare pe heap de doar 15 octeți per conexiune (311,2 KiB în total de memorie pe heap, detalii în [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) și [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Motor nativ pe toate platformele: Linux utilizează implicit `io_uring` pe nucleele moderne (5.1+) cu păstrarea offload-ului de nucleu; pe nucleele vechi sau în containerele restricționate revine automat la `epoll`; backend-ul se poate specifica prin `RuntimeBuilder::backend` / `Backend` sau `HIO_LINUX_BACKEND`, iar backend-ul efectiv se interoghează prin `Runtime::backend()`; macOS adaptează nivelurile de servicii pentru nucleele mari/mici și indiciile de octeți de evenimente; Windows integrează verificarea de viață cu zero octeți și inelele de intrare/ieșire fără fire. Fiecare platformă este împachetată și compilată în mod izolat.
- Optimizare adaptivă pe platformă: la compilare se detectează consumul redus de energie, cotele de CPU cgroup și nodurile NUMA locale; se trece automat la așteptare prin interrupte, se evită firele de polling ale nucleului și se alocă coada circulară pe nodul local; firele blocante se degradează în funcție de platformă (nivel de servicii în fundal pe macOS, EcoQoS pe Windows, limitare la setul de nuclee de eficiență energetică pe Linux) și pot fi suprascrise prin `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Funcționalități decuplate orthogonal: infrastructura de rețea, transferul pe flux, datograme, socluri locale, citire/scriere fișiere, rezolvarea numelui de domeniu, transferul criptat și solicitările hipertext sunt decuplate între ele; funcționalitățile se activează la cerere, iar modulele neactivate au zero cost de compilare.
- Împrumut de proprietate pur: pe întregul stack se bazează pe modelul de împrumut de proprietate și fereastră gestionată fără copiere; fluxurile criptate folosesc criptare/decriptare în loc fără dublu buffer și suportă offload în nucleu; motorul de solicitări utilizează chei de site inline și scanare vectorială pe lățimea unui cuvânt.

## Structură ierarhică a pachetelor

Proiectul conține 33 de membri de workspace: 30 de crate principale, împărțite în șapte grupuri — contract, bază, fundamente POSIX, backend, programare, domeniu și fatadă — plus suita de evaluare cross-runtime `hio_bench`, benchmark-ul independent de comparație a memoriei inactivate `hio_bench_mem` și pachetul de adaptare Ctrl+C `hio_ctrl_c`.

1. Stratul de contracte: `hio_trait` (protocol de fragmentare a bufferelor, topologie hardware, trezire inter-nucleară și trăsături de drivere ortogonale).
2. Stratul de bază: `hio_slab` (listă invazivă și tabele de sloturi pe pagini micro), `hio_buf` (fragmentare cu pointeri goi, bufferi de slice neatomice, cinci niveluri de pool de memorie și combinatori de flux generici), `hio_queue` (inel de memorie partajată fără lock între procese, tabele de sloturi cu lock de secvență și sincronizare prin așteptare de adresă).
3. Stratul de bază POSIX: `hio_posix` (învăluirea POSIX partajată de backend-urile Linux și macOS), `hio_linux_sys` (primitivile de sistem partajate de cele două bucle de evenimente Linux), `hio_fsblock` (motorul de fișiere blocant, care generează forward-ul driverelor de fișiere prin `fs_driver_impl!`), `hio_reactor` (motorul de gata partajat de cele două bucle de evenimente POSIX, care generează forward-ul driverelor de socket prin `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` și `uds_driver_impl!`).
4. Stratul de backend: `hio_uring` (conexiune directă la inelele `io_uring` fără învăluire, așteptătoarele multi-shot partajază mașina de stări `multishot`), `hio_linux` (adaptare automată între `io_uring` și `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend-ul de testare haotică deterministă în memorie pură `hio_mock` și backend-ul bare-metal `hio_bare`. Driverii de socket și fișiere pentru `hio_epoll` și `hio_mac` sunt generați de macro-urile din stratul de bază; se păstrează doar bucla de evenimente, mânerul public și apelurile de sistem de platformă.
5. Stratul de programare: `hio_exec` (bucle de evenimente pe un singur nucleu și pool blocant cu pornire lentă), `hio_sync` (primitivă de sincronizare cu stack inline și alocare zero de heap), `hio_mesh` (rețea de canale inter-nucleare cu alocare lentă la cerere), `hio_chan` (canale fără lock, blocante și asincrone).
6. Stratul de domeniu: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` și `hio_req`.
7. Stratul de fatadă: `hio_macro` (macro procedural pur std, zero dependențe) și fatada de asamblare statică de nivel superior `hio` (numele de pachet și numele de bibliotecă sunt ambele `hio`; simbolurile interne de ajustare și conectare sunt encapsulate prin `#[doc(hidden)]`; caracteristica `idle-poll` este păstrată exclusiv în acest strat de fatadă).
8. Strat de adaptare: `hio_ctrl_c` (latch de polling pentru `Ctrl+C` situat deasupra fațadei, depinde de caracteristica `signal` a `hio`).
9. Suița de evaluare: `hio_bench` (benchmark de performanță cross-runtime) și `hio_bench_mem` (dovadă a consumului de memorie pentru conexiuni inactivate în proces izolat).

## Utilizare și interfață

Împărțirea sarcinilor și evoluția arhitecturii sunt prezentate în [issue](https://atomgit.com/net3/hio/tree/main/issue). Numele pachetului pentru pachetul fațadă este `hio`, iar numele bibliotecii este `hio`.

Fațada activează implicit doar `macro`; exemplul pentru un singur nucleu de mai jos necesită activarea funcției `req` (care include implicit `tcp`, `dns`, `tls`, `fs`), iar exemplul pentru mai multe nuclee necesită `tcp`.

Exemplu minim de execuție pe un singur nucleu:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Se creează clientul, se trimite o cerere HTTPS și se citește întregul corp al răspunsului
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Interfață nouă

Fațada `hio::tcp` include noi funcții utile bazate pe nucleul curent, eliminând necesitatea creării manuale a `NetCore`:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: leagă adresa de ascultare pe nucleul de runtime curent; al doilea activează reutilizarea adresei.
- `connect`: conectează la o adresă numerică.
- `connect_host`: conexiune directă pentru un literal IP; numele de gazdă se rezolvă alternat A/AAAA, iar pentru fiecare adresă se rulează o cursă cu întârzieri staggregate; o familie defectă sau o adresă moarte costă doar o fracțiune dintr-un RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: obține rezolutorul intrat pe fir pentru nucleul curent.

Pe partea de bufer și fișiere s-au adăugat două interfețe noi:

- `hio::buf::ReadRentExt::append(buf)`: citește direct în capacitatea rămasă a unui `Vec` și extinde lungimea; dacă capacitatea liberă este zero, returnează `Ok(0)`, fără alocări intermediare.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: scrierea poziționată folosește acum un primitor partajat; backend-ul trimite la deplasări explicite, permițând scrieri simultane pe intervale disjuncte.

Pentru polling-ul `Ctrl+C` / `SIGTERM`, consultați crate-ul independent [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Exemplu de ascultare simetrică multi-nucleu (zero cost de cozi între nuclee):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Se leagă și se reutilizează adresa de ascultare
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Primire în fereastră gestionată, apoi scriere înapui zero-copy, neschimbat
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
