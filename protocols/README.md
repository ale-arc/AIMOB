# Protocolos

Esta pasta guarda contratos versionados e vetores de teste do aplicativo offline. Os testes leem os arquivos daqui. Mudar um arquivo muda o contrato, então a mudança precisa de versão nova ou de um motivo registrado.

## Protocolos vivos

| Diretório | O que fixa | Quem lê |
| --- | --- | --- |
| `ipc/` | Formato de fio entre `apps/web` e o núcleo Tauri (`wire-fixtures.json`) e variantes cobertas (`wire-coverage.json`) | testes do `apps/desktop` e do cliente em `apps/web` |
| `method-execution/` | Interface de execução de métodos: entradas, resultados e conformidade do runtime | `crates/aimob-engine`, `crates/aimob-core` e `packages/contracts` |

## Vetores dos métodos

Os demais diretórios guardam vetores numéricos e de regras dos métodos de cálculo, um diretório por assunto. Cada um é lido pelo módulo correspondente de `crates/aimob-engine` (fatores em `factors/`, regressão linear em `linear/`):

- Regressão linear: `linear-numerics/`, `lognormal-mean-interval/`, `model-search-table/`, `urban-inference-review/`, `urban-linear-diagnostics/`, `urban-linear-inference/`, `urban-linear-sanitation/` (operador das sugestões de saneamento) e `y-retransformation/`.
- Renda: `financial-decimal/` (aritmética decimal exata compartilhada pelos métodos financeiros), `urban-income-schedule/` (base monetária, taxas e cronograma mensal), `urban-income-capitalization/` (formação da renda líquida e capitalização direta), `urban-income-dcf/` (fluxo de caixa descontado mensal e residual), `urban-involutive/` (involutivo com aquisição linear do terreno) e `urban-income-scenarios/` (cenários, sensibilidades e escolha das três famílias), lidos por `financial/`.
- Custo: `urban-cost-composition/` (fontes, áreas equivalentes, orçamento, CUB e mapa de cobertura da reprodução das benfeitorias, com a base normativa na [pesquisa da NBR 12721](../docs/research/2026-10-05-nbr12721-cub-budget.md)), `urban-cost-depreciation/` (depreciação por coeficiente documentado ou analítica, custo de reedição e Tabelas 6/7) e `urban-cost-evolutive/` (terreno, fator de comercialização, cenários do evolutivo e Tabelas 10/11), lidos por `financial/cost`.
- Fatores: `urban-factor-documentary-framing/`, `urban-factor-homogenization/`, `urban-factor-mean-interval/`, `urban-factor-sample-judgments/`, `urban-factor-sanitation-preview/`, `urban-factor-sources/` e `urban-factor-value-conversion/`.

## Protocolos congelados

Os protocolos `http/` e `cross-runtime/` da arquitetura cliente-servidor (ADR 0040) saíram desta pasta e ficam só na branch `agents/arquitetura-execucao-congelada`. O workspace offline não os usa (ADR 0042).
