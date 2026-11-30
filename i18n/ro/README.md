# hio

Runtime asincron, cu un fir pe nucleu și consum redus de memorie, proiectat special pentru motoare de stocare și transport de rețea pe multiple căi.

Fiecare nucleu de execuție rulează independent propriul buclă de evenimente și propriul bazin de memorie; pe calea fierbinte, operațiile atomice și concurența pe blocări sunt eliminate, iar după recurgerea vârfurilor de concurență ridicată, memoria fizică liberă este returnată automat către sistemul de operare.

## Caracteristici principale

- Programare pe un singur nucleu: antet de sarcină cu contor părtinitor de 56 de octeți, inel fix de pregătire de 2 KB cu listă înlănțuită intruzivă de depășire, roată temporală ierarhică cu bitmap de 4 KB, memorie rezidentă pe un singur nucleu sub 64 KB, zero instrucțiuni atomice pe calea fierbinte.
- Recuperare elastică a paginilor fizice: tabel de sloturi cu hartă de biți pe două niveluri pentru micro-pagini de 4 KB, combinat cu o limită inferioară monotonă pe generații pentru a preveni potrivirile greșite, cinci trepte de bazin de buffer aliniate pe pagini care returnează automat memoria fizică în funcție de un prag de nivel alunecător, memoria în spațiul utilizator pentru 100 000 de conexiuni inactive sub 13 MB.
- Motor nativ pe toate platformele: Linux utilizează implicit `io_uring` pe nucleele moderne (5.1+) cu păstrarea offload-ului de nucleu; pe nucleele vechi sau în containerele restricționate revine automat la `epoll`; backend-ul se poate specifica prin `RuntimeBuilder::backend` / `Backend` sau `HIO_LINUX_BACKEND`, iar backend-ul efectiv se interoghează prin `Runtime::backend()`; macOS adaptează nivelurile de servicii pentru nucleele mari/mici și indiciile de octeți de evenimente; Windows integrează verificarea de viață cu zero octeți și inelele de intrare/ieșire fără fire. Fiecare platformă este împachetată și compilată în mod izolat.
- Optimizare adaptivă pe platformă: la compilare se detectează consumul redus de energie, cotele de CPU cgroup și nodurile NUMA locale; se trece automat la așteptare prin interrupte, se evită firele de polling ale nucleului și se alocă coada circulară pe nodul local; firele blocante se degradează în funcție de platformă (nivel de servicii în fundal pe macOS, EcoQoS pe Windows, limitare la setul de nuclee de eficiență energetică pe Linux) și pot fi suprascrise prin `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Funcționalități decuplate orthogonal: infrastructura de rețea, transferul pe flux, datograme, socluri locale, citire/scriere fișiere, rezolvarea numelui de domeniu, transferul criptat și solicitările hipertext sunt decuplate între ele; funcționalitățile se activează la cerere, iar modulele neactivate au zero cost de compilare.
- Împrumut de proprietate pur: pe întregul stack se bazează pe modelul de împrumut de proprietate și fereastră gestionată fără copiere; fluxurile criptate folosesc criptare/decriptare în loc fără dublu buffer și suportă offload în nucleu; motorul de solicitări utilizează chei de site inline și scanare vectorială pe lățimea unui cuvânt.

## Evaluare a performanței

Comparat cu `tokio`, `smol`, `compio`, `monoio` și diverse biblioteci de canale, cozi și buffere de octeți pe 11 mașini reale, pe aceeași mașină, acoperind Linux (x86_64, aarch64), macOS și Windows, în total 100 de scenarii comparabile.

Rata de accelerare medie geometrică față de cel mai bun competitor (mai mare decât 1 înseamnă că hio este mai rapid):

| Platformă | Număr de hosturi | Rată de accelerare |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Primitivele de sincronizare, rezoluția numelor de domenii, semnalele, temporizatoarele și derivarea sarcinilor sunt clar în avantaj; ecoul pachetelor mici de rețea și tabelul de sloturi rămân în urmă, diferențele și elementele de îmbunătățit fiind înregistrate în [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Sintezele pe categorii, comparațiile pe scenarii și detaliile pe mașini se găsesc în [raportul de evaluare](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Structură ierarhică a pachetelor

Proiectul conține 31 de membri ai spațiului de lucru: 30 de crate nucleu pe cele șase straturi plus stratul de bază POSIX, în plus suita de evaluare între runtimes `hio_bench`.

1. Stratul de contracte: `hio_trait` (protocol de fragmentare a bufferelor, topologie hardware, trezire inter-nucleară și trăsături de drivere ortogonale).
2. Stratul de bază: `hio_slab` (listă invazivă și tabele de sloturi pe pagini micro), `hio_buf` (fragmentare cu pointeri goi, bufferi de slice neatomice, cinci niveluri de pool de memorie și combinatori de flux generici), `hio_queue` (inel de memorie partajată fără lock între procese, tabele de sloturi cu lock de secvență și sincronizare prin așteptare de adresă).
3. Stratul POSIX de bază: `hio_posix` (învelitoare POSIX partajate de backend-urile Linux și macOS), `hio_linux_sys` (primitivă de sistem partajate de cele două bucle de evenimente Linux), `hio_fsblock` (motor de fișiere blocant), `hio_reactor` (motor de ready partajat de cele două bucle de evenimente POSIX).
4. Stratul de backend: `hio_uring` (conectare directă la inelul `io_uring` fără învelitoare), `hio_linux` (adaptare automată între `io_uring` și `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, backend determinist pentru testare a haosului în memorie pură `hio_mock` și backend bare-metal `hio_bare`.
5. Stratul de programare: `hio_exec` (bucle de evenimente pe un singur nucleu și pool blocant cu pornire lentă), `hio_sync` (primitivă de sincronizare cu stack inline și alocare zero de heap), `hio_mesh` (rețea de canale inter-nucleare cu alocare lentă la cerere), `hio_chan` (canale fără lock, blocante și asincrone).
6. Stratul de domeniu: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` și `hio_req`.
7. Stratul de fațadă: `hio_macro` (macro procedural cu zero dependențe, exclusiv standard library) și fațada de asamblare statică de nivel superior `hio`.
8. Suita de evaluare: `hio_bench` (benchmarks între runtimes).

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
