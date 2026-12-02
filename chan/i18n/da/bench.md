hio_chan dækker 36 sammenlignelige scenarier med en geometrisk gennemsnitlig hastighedsfaktor på ×1.

![hio_chans geometriske speedup i forhold til hver konkurrent](https://x-0.kdns.fr/WKtV8tvZtpTh6nKGqEjQ7jFYy715P6Bk80uuPbbIj_c)

| Konkurrent | Antal scenarier | Geometrisk middelhastighedsforbedring |
| --- | ---: | ---: |
| tokio | 4 | 1.5 |
| kanal | 25 | 1 |
| crossfire | 28 | 1 |
| crossbeam | 21 | 0.9 |
| flume | 5 | 0.9 |
| std | 2 | 0.8 |

> Større end 1 betyder, at hio er hurtigere.
