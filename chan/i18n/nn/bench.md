hio_chan dekkjer 36 samanliknbare scenarier, geometrisk gjennomsnittleg speedup ×0,8.

![Geometrisk gjennomsnittleg speedup for hio_chan i forhold til kvar konkurrent](https://x-0.kdns.fr/58eRrBEAUr5oWiR33bA3FsS6Pu2IRBxNVPl1KH2Ks_A)

| Konkurrent | Tal på scenarier | Geometrisk gjennomsnittleg speedup |
| --- | ---: | ---: |
| tokio | 4 | 1.3 |
| std | 3 | 0.8 |
| kanal | 27 | 0.8 |
| crossfire | 30 | 0.8 |
| crossbeam | 21 | 0.7 |
| flume | 5 | 0.6 |

> Større enn 1 tyder at hio er raskare.
