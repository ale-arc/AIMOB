# Evidência: significado dos métodos e resultados tipados

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer `aimob-runtime`, o worker, a leitura por HTTP e as provas em Docker e PostgreSQL. O reconhecimento tipado dos resultados continua no produto, entre `aimob-engine` e `aimob-core`.

Verificação local em 2026-10-03, branch `agents/deepen-method-results`, baseada em `1d61f978ffd97a598dc00643c70456e0b8b2b31f`. Recorte aprovado: regressão, busca de modelos e fatores, do motor Rust à interface Effect, sem mudança dos algoritmos científicos. Aplica o ownership das ADRs 0005 e 0040.

## Interface e responsabilidades

`aimob-engine::methods::Command` reconhece a entrada e executa o método. Sua interface não recebe organização, job ou tentativa. O worker conserva entrega, leases, cancelamento e persistência; deixou de construir DTOs de fila dentro do motor e de acrescentar a identidade do avaliando ao resultado de fatores.

`RecognizedResult` conserva o JSON integral e reconhece o significado específico de cada método. `adoption_basis(subject_id)` resolve a estimativa, o intervalo disponível, a contagem efetiva e as estatísticas aplicáveis para um avaliando identificado. A busca fornece candidatos e recusa essa operação. A decisão profissional escolhe o valor e a justificativa; a montagem documental consome a base reconhecida, sem procurar projeções por posição nem remontar campos internos do resultado.

O compilador de aplicação passou de `Document::compile` para `aimob-runtime::methods::prepare`. Regras comuns de validação do caso continuam no documento. A verificação de integridade dos resultados é compartilhada entre leitura HTTP de cálculos concluídos, adoção e montagem documental e cobre o JSON integral antes de sua interpretação tipada. A resposta conserva o conteúdo original; resultados documentais seguem o transporte próprio de artefatos.

Na interface, o envelope de execução é discriminado pelo método. Schemas Effect validam os resultados de regressão, busca e fatores; `regressionPresentation` fornece coeficientes, observações, projeções e diagnósticos tipados ao Workbench. Intervalo indisponível conserva seu motivo. Campos adicionais de evidência e ausências legítimas permanecem no transporte.

## Compatibilidade e precisão

As três capturas compartilhadas em `protocols/method-execution/runtime-0.1.0/result-conformance.json` vieram diretamente do JSONB do servidor de testes anterior, conservando lexemas numéricos e hashes gravados. São vetores estruturais, sem função de oráculo científico ou assurance.

A leitura anterior de serde_json 1.0.151, sem `float_roundtrip`, podia deslocar certos números em 1 ULP. Por exemplo, `0.9380831500000001` era lido como `0.93808315`. O resultado devolvido por HTTP então deixava de reproduzir o hash originalmente gravado, embora o PostgreSQL conservasse o número original. A feature `float_roundtrip` foi habilitada na dependência existente; nenhum algoritmo de canonicalização ou hash foi alterado.

Com a leitura corrigida, os três hashes originais conferem em testes Rust. As 12 execuções concluídas anteriores também foram lidas por HTTP e pelos schemas Effect com resultados iguais ao JSONB original e hashes inalterados. A comparação textual de todos os campos persistidos dessas 12 execuções, capturados antes e depois da atualização e integração, foi idêntica. Não houve backfill, alteração de resultados ou reset de volumes. A resposta HTTP pode recuperar o último dígito que o leitor anterior perdia; não se promete igualdade com a representação numérica degradada desse leitor.

`inputHash` da execução permanece distinto do `input_hash` específico do cálculo. Defaults das structs e extensões de evidência não são usados para reconstruir silenciosamente o conteúdo selado.

## Validações executadas

| Validação | Evidência |
|---|---|
| `bun run test` | 52 testes Rust, 301 de contratos TypeScript e 503 web: 856 passaram |
| `bun run typecheck` | TypeScript dos contratos/web e Cargo de todos os targets: exit 0 |
| `bun run lint` | ESLint, rustfmt e Clippy com warnings como erros: exit 0 |
| `bun run build` | Contratos, web e workspace Rust release: exit 0 |
| Docker build e atualização | API, worker, migrador e web reconstruídos; serviços saudáveis; migrador terminou com sucesso; volumes preservados |
| `bun run test:integration` | 16 verificações reais em HTTP, Supabase Auth, PostgreSQL, worker, Gotenberg, veraPDF e Storage: exit 0 |
| Compatibilidade anterior | 12 registros integrais idênticos no banco; resultados e hashes originais lidos pela API e Effect |
| Navegador | Regressão com duas projeções e inferência, candidatos de busca e fatores concluídos; nenhum erro/warning de console na inspeção |

Os novos testes cobrem leitura dos três resultados anteriores sem perda de evidência, método incorreto, identidade duplicada, avaliando estrangeiro, busca não adotável, intervalo ausente com/sem motivo e recusa de hash faltante ou divergente. A leitura pública recusa cálculo concluído sem resultado/selo, mas conserva execuções ainda na fila. Um ajuste perfeito atravessa o seam sem fabricar F ou p quando a inferência está indisponível. As suítes científicas anteriores foram preservadas.

A integração ampliou o smoke existente: candidatos não podem ser adotados; fatores recusam outro avaliando do mesmo caso; uma adoção válida de fatores gera DOCX/PDF/A. O fluxo de regressão continua comprovando snapshot congelado, isolamento RLS, idempotência, cancelamento, armazenamento íntegro e revisão independente.

Logs locais: `output/deepen-{test,typecheck,lint,build,docker-build,docker-up,integration}.log`. Captura da regressão: `output/deepen-method-results.png`. Baselines privados de teste e helpers ficam em `output/` e `tmp/`, ignorados pelo Git.

## Limites

Não há nova qualificação normativa, alteração de kernels financeiros ou implantação externa. Diagnósticos detalhados, ANOVA, inferência robusta e enquadramento conservam evidência JSON; reconhecimento estrutural não prova sozinho a coerência científica de todas as métricas e candidatos. A homogeneização, a prévia de saneamento dos fatores e a comparação clássica × robusta do enquadramento passaram a tabelas rotuladas (#28); outros painéis da bancada ainda exibem JSON. O laudo continua usando o template inicial descrito na reconstrução. Os avisos anteriores de chunks web maiores que 500 kB permanecem. Esta refatoração muda ownership, reconhecimento e transporte; não implementa as capacidades pendentes no [estado do produto](../IMPLEMENTATION_STATUS.md).
