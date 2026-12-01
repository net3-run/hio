hio_chan dekker 36 sammenlignbare scenarioer, med en geometrisk gjennomsnittlig speedup på ×0,8.

![Geometrisk gjennomsnittlig speedup for hio_chan i forhold til de ulike konkurrentene](https://x-0.kdns.fr/58eRrBEAUr5oWiR33bA3FsS6Pu2IRBxNVPl1KH2Ks_A)

| Konkurrent | Antall scenarioer | Geometrisk gjennomsnittlig speedup |
| --- | ---: | ---: |
| tokio | 4 | 1.3 |
| std | 3 | 0.8 |
| kanal | 27 | 0.8 |
| crossfire | 30 | 0.8 |
| crossbeam | 21 | 0.7 |
| flume | 5 | 0.6 |

> En verdi større enn 1 betyr at hio er raskere.
