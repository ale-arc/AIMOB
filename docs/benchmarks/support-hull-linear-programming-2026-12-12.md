# Benchmark da pertença ao envoltório por programação linear

- Data: 12 de dezembro de 2026
- Motor: `aimob-engine 0.1.0`, contrato `multivariate_support/1.1.0` ([#38](https://github.com/ale-arc/AIMOB/issues/38))
- Máquina: Intel Core i7-12700H, Windows 11 Pro, `rustc 1.100.1`, perfil `release`, uma thread

Comando: `cargo test --release -p aimob-engine --lib mede_a_programacao_linear -- --ignored --nocapture`

## Resultado

Tempo por avaliando, em 20 avaliandos por linha. A admissão do estrato (pontos distintos e posto afim) roda uma vez por estrato.

| Estrato (pontos × dimensões) | Avaliandos | Admissão | Mediana | Máximo | Dentro | Fora | Indisponível |
|---|---|---:|---:|---:|---:|---:|---:|
| 400 × 6 | centro | 0,11 ms | 0,05 ms | 0,07 ms | 20 | 0 | 0 |
| 400 × 6 | meio | 0,11 ms | 0,05 ms | 0,06 ms | 20 | 0 | 0 |
| 400 × 6 | borda | 0,11 ms | 0,05 ms | 0,07 ms | 11 | 9 | 0 |
| 1.000 × 10 | centro | 0,51 ms | 0,21 ms | 0,48 ms | 20 | 0 | 0 |
| 1.000 × 10 | meio | 0,51 ms | 0,22 ms | 0,38 ms | 20 | 0 | 0 |
| 1.000 × 10 | borda | 0,51 ms | 0,27 ms | 0,38 ms | 3 | 17 | 0 |
| 6.400 × 10 | centro | 16,9 ms | 1,5 ms | 2,0 ms | 20 | 0 | 0 |
| 6.400 × 10 | meio | 16,9 ms | 1,7 ms | 2,2 ms | 20 | 0 | 0 |
| 6.400 × 10 | borda | 16,9 ms | 2,8 ms | 3,7 ms | 8 | 12 | 0 |
| 6.400 × 50 | centro | 18,0 ms | 67 ms | 86 ms | 20 | 0 | 0 |
| 6.400 × 50 | meio | 18,0 ms | 232 ms | 327 ms | 0 | 20 | 0 |
| 6.400 × 50 | borda | 18,0 ms | 75 ms | 130 ms | 0 | 20 | 0 |

Todo avaliando recebeu resposta certificada.

## Como ler

O conjunto é sintético e determinístico: coordenadas uniformes em [−1,7; 1,7] com semente `14653`, e avaliandos uniformes em ±0,1 (centro), ±0,8 (meio) e ±1,6 (borda). O estrato de 400 × 6 é o do critério de aceite da #38; o de 6.400 × 50 é o tamanho do [benchmark da regressão](regression-6400x50-2026-07-27.md).

A regra de Bland aceita qualquer ordem fixa das colunas. Com a ordem pelas coordenadas, os avaliandos do centro em 6.400 × 50 gastavam os 50.000 pivôs do contrato (5 a 8 s) e saíam indisponíveis. Com a ordem pela distância ao avaliando, usada no motor, o mesmo caso se decide em cerca de 0,1 s.
