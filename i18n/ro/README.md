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

Primițiile de sincronizare (×6,6), rezolvarea numelor de domeniu (×4,4), temporizoarele (×3,8), semnalele (×3) și generarea de task-uri (×2,6) sunt în avans; canalele, rețeaua și clientul de cereri au ajuns la paritate cu referința (×1); doar tabela de sloturi (×0,7) rămâne în urmă. Îmbunătățirile sunt înregistrate în [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Agregate pe categorii, comparații pe scenarii și detalii pe instanțe se regăsesc în [raportul de evaluare](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md).

## Caracteristici principale

- Programare pe un singur nucleu: antet de sarcină cu contor părtinitor de 56 de octeți, inel fix de pregătire de 2 KB cu listă înlănțuită intruzivă de depășire, roată temporală ierarhică cu bitmap de 4 KB, memorie rezidentă pe un singur nucleu sub 64 KB, zero instrucțiuni atomice pe calea fierbinte.
- Reciclare elastică a paginilor fizice: tabela de sloturi cu biți pe două niveluri pentru micro-pagini de 4 KB, combinată cu `PagedGenSlab` fără discriminant și limita inferioară monotonă a generației pentru a preveni nescocirea; piscina de buffer cu cinci niveluri de aliniere pe pagini restituie automat memoria fizică în funcție de pragul glisant. Combinat cu modulul `idle` din `hio_tcp`, pe Linux, 20.000 de conexiuni TCP inactive consumă doar 15 octeți de heap pe conexiune (311,2 KiB în total pe heap, detalii în [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) și [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Motor nativ pe toate platformele: Linux utilizează implicit `io_uring` pe nucleele moderne (5.1+) cu păstrarea offload-ului de nucleu; pe nucleele vechi sau în containerele restricționate revine automat la `epoll`; backend-ul se poate specifica prin `RuntimeBuilder::backend` / `Backend` sau `HIO_LINUX_BACKEND`, iar backend-ul efectiv se interoghează prin `Runtime::backend()`; macOS adaptează nivelurile de servicii pentru nucleele mari/mici și indiciile de octeți de evenimente; Windows integrează verificarea de viață cu zero octeți și inelele de intrare/ieșire fără fire. Fiecare platformă este împachetată și compilată în mod izolat.
- Optimizare adaptivă pe platformă: la compilare se detectează consumul redus de energie, cotele de CPU cgroup și nodurile NUMA locale; se trece automat la așteptare prin interrupte, se evită firele de polling ale nucleului și se alocă coada circulară pe nodul local; firele blocante se degradează în funcție de platformă (nivel de servicii în fundal pe macOS, EcoQoS pe Windows, limitare la setul de nuclee de eficiență energetică pe Linux) și pot fi suprascrise prin `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Funcționalități decuplate orthogonal: infrastructura de rețea, transferul pe flux, datograme, socluri locale, citire/scriere fișiere, rezolvarea numelui de domeniu, transferul criptat și solicitările hipertext sunt decuplate între ele; funcționalitățile se activează la cerere, iar modulele neactivate au zero cost de compilare.
- Împrumut de proprietate pur: pe întregul stack se bazează pe modelul de împrumut de proprietate și fereastră gestionată fără copiere; fluxurile criptate folosesc criptare/decriptare în loc fără dublu buffer și suportă offload în nucleu; motorul de solicitări utilizează chei de site inline și scanare vectorială pe lățimea unui cuvânt.

## Structură ierarhică a pachetelor

Spatiul de lucru este organizat pe straturi în funcție de direcția dependențelor: contracte, fundament, bază POSIX, back-end, planificare, domeniu și protocoluri, aplicații, fațadă, plus un set de evaluare inter-runtimă. Fiecare strat depinde doar de straturile inferioare; membrii pot fi publicați independent.

1. Stratul de contracte: `hio_trait` (protocol de fragmentare a bufferelor, topologie hardware, trezire inter-nucleară și trăsături de drivere ortogonale).
2. Stratul de bază: `hio_slab` (listă invazivă și tabele de sloturi pe pagini micro), `hio_buf` (fragmentare cu pointeri goi, bufferi de slice neatomice, cinci niveluri de pool de memorie și combinatori de flux generici), `hio_queue` (inel de memorie partajată fără lock între procese, tabele de sloturi cu lock de secvență și sincronizare prin așteptare de adresă).
3. Stratul de bază POSIX: `hio_posix` (învăluirea POSIX partajată de backend-urile Linux și macOS), `hio_linux_sys` (primitivile de sistem partajate de cele două bucle de evenimente Linux), `hio_fsblock` (motorul de fișiere blocant, care generează forward-ul driverelor de fișiere prin `fs_driver_impl!`), `hio_reactor` (motorul de gata partajat de cele două bucle de evenimente POSIX, care generează forward-ul driverelor de socket prin `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` și `uds_driver_impl!`).
4. Stratul de backend: `hio_uring` (conexiune directă la inelele `io_uring` fără învăluire, așteptătoarele multi-shot partajază mașina de stări `multishot`), `hio_linux` (adaptare automată între `io_uring` și `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend-ul de testare haotică deterministă în memorie pură `hio_mock` și backend-ul bare-metal `hio_bare`. Driverii de socket și fișiere pentru `hio_epoll` și `hio_mac` sunt generați de macro-urile din stratul de bază; se păstrează doar bucla de evenimente, mânerul public și apelurile de sistem de platformă.
5. Stratul de programare: `hio_exec` (bucle de evenimente pe un singur nucleu și pool blocant cu pornire lentă), `hio_sync` (primitivă de sincronizare cu stack inline și alocare zero de heap), `hio_mesh` (rețea de canale inter-nucleare cu alocare lentă la cerere), `hio_chan` (canale fără lock, blocante și asincrone).
6. Domeniul și stratul de protocol: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` și `hio_req`, precum și `hio_http_base` partajat de client și server (gramatica câmpurilor, Huffman și numerele cu prefix comune HTTP/1.1, HTTP/2 și HTTP/3), `hio_h2` (HPACK, encodare/decodare a cadrelor RFC 9113 și poarta de difuzare a generiilor pe nucru unic) și `hio_http1` (scanare SIMD a bytes de control, tabelul de token-uri RFC 9110, segmentarea rândurilor de câmpuri, fereastra de precitire și decodarea chunked).
7. Stratul de aplicații: `hio_srv` (server HTTP/1.1, HTTP/2 și HTTP/3), `hio_srv_mw` (middleware HTTP general: IP de client de încredere, CORS, limitare a dimensiunii corpului cererii și durată cerere), `hio_restart` (preluare fără întrerupere a ascultării și distribuire eBPF), `hio_quic` (transport QUIC), `hio_quic_dcid` (layout ID conexiune de destinație QUIC, partajat între stack-ul userspace și rutele de repornire eBPF), `hio_h3` (HTTP/3 și QPACK), `hio_api_core` (nucleu RPC icode pentru un singur nucleu), `hio_api_cookie` (middleware și extractor de cookie-uri de dispozitiv), `hio_api_captcha` (extractor de credențiale pentru reîncercarea captcha), `hio_api_gen` (scanare API fără macro și generare de cod), `hio_cert` (cache dinamic de certificate pentru un singur nucleu) și `hio_cert_trait` (contract de încărcare certificate).
8. Stratul de fațadă: `hio_macro` (macro procesuale fără nicio dependență, doar standard library) și fațada de asamblare statică de nivel superior `hio` (numele de pachet și numele de librărie sunt ambele `hio`; simbolurile interne de ajustare și conectare sunt închise cu `#[doc(hidden)]`).
9. Suița de evaluare: `hio_bench` (benchmark de performanță cross-runtime) și `hio_bench_mem` (dovadă a consumului de memorie pentru conexiuni inactivate în proces izolat).

## Utilizare și interfață

Împărțirea sarcinilor și evoluția arhitecturii sunt prezentate în [issue](https://atomgit.com/net3/hio/tree/main/issue). Numele pachetului pentru pachetul fațadă este `hio`, iar numele bibliotecii este `hio`.

Fațada activează implicit `macro`, `epoll`, `uring`; exemplele de mai jos pentru un singur nucleu necesită activarea feature-ului `req` (care implică implicit `tcp`, `dns`, `tls`, `fs`), iar exemplele multi-nucleu necesită activarea `tcp`.

Fațada exponează, de asemenea, tabelul de sloturi generic `hio::slab`, gramatica formatului pe fir și encodarea/decodarea `hio::http` și backend-ul de testare determinist `hio::mock`; implementările de protocol și testele pot fi reutilizate direct, fără a fi necesară conectarea directă la pachetele de nivel inferior.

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

### Interfețe de conveniență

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
- `connect_host` (necesită feature-ul `dns`): conectare directă pentru literalii IP; numele de domeniu sunt rezolvate alternativ A/AAAA, iar fiecare adresă concurează cu un decalaj, astfel încât o familie defectă sau o adresă moarte costă doar un RTT de margină.
- `hio::current_resolver` / `hio::try_current_resolver`: obține resolverul per-thread pentru nucleul curent.

Interfețe de conveniență pentru buffer și fișiere:

- `hio::buf::ReadRentExt::append(buf)`: citește direct în capacitatea rămasă a unui `Vec` și extinde lungimea; dacă capacitatea liberă este zero, returnează `Ok(0)`, fără alocări intermediare.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: scrierea poziționată folosește acum un primitor partajat; backend-ul trimite la deplasări explicite, permițând scrieri simultane pe intervale disjuncte.

Exemplu de ascultare simetrică multi-nucleu (zero cost de cozi între nuclee):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // Se leagă și se reutilizează adresa de ascultare
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // Primire în fereastră administrată, apoi rescriere identică (`write` adaptează zero-copy în funcție de dimensiunea sarcinii utile)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
