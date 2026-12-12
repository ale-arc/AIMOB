# Enquadramento e julgamento profissional por regressão — #605

> **Documento histórico em parte.** A [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) suspendeu a arquitetura cliente-servidor em que esta verificação rodou. Deixaram de valer as rotas HTTP, a RLS, os papéis, o PDF/A por veraPDF e a prova `framing-smoke.mjs` em Docker. O enquadramento e o registro do julgamento profissional continuam no produto, sobre `aimob-core` e SQLite.

O runtime Rust/Supabase produz evidências por avaliando e registra a conferência profissional como ato imutável. A etapa **Laudo** do Workbench apresenta os itens, pontos, precisão, fronteiras, pendências e histórico; uma decisão de adoção pode vincular explicitamente um julgamento da mesma execução e do mesmo avaliando. A montagem documental transcreve esse registro congelado.

## Fonte e identidade

A conferência de 03/10/2026 utilizou `C:/Users/alexa/Documents/TRABALHO/AVALIMOB/REFERENCIAS/NBR-14653-2-2011-Imoveis-Urbanos-ale.pdf`, SHA-256 `990736a8e623c0f10ba1f3a9cebd876ddc49c28b6038b1d6d4b884e32e9180db`. Foram examinadas as páginas impressas 22–26 e 34–38: Tabelas 1/2/5, requisitos adicionais de 9.2.1.1, procedimentos do Anexo A e restrições de A.5/A.7. Tabelas 1/2 também foram conferidas visualmente. O exemplar não é redistribuído.

O perfil novo `NBR14653-2@2011.v5` amplia a v4 com requisitos adicionais do Grau III e proibições de interpolação em representações dicotômicas e códigos ajustados. Selo: `9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151`. As identidades anteriores permanecem intactas. O carregamento recalcula o hash sem o próprio campo `profileHash`, confere o manifesto oficial e a referência declarada e recusa regras incompletas. Perfil personalizado permanece explicitamente não normativo e não registra grau normativo oficial.

## Cálculo e conferência

- Os seis itens da Tabela 1 conservam referência, critérios/limiares, observado e pontuação. O número de regressoras alimenta os mínimos do perfil. A Tabela 2 decide o candidato pelos pontos e pelos itens obrigatórios; a ordenação dos graus pertence a `FoundationGrade`.
- Itens profissionais não recebem grau por ausência. O cálculo publica pontuação automática parcial e limite candidato automático; o julgamento acrescenta caracterização/identificação documentadas e registra o grau final sustentado ou a ausência de grau justificada. Grau III também exige os quatro requisitos de 9.2.1.1 e a adoção da estimativa central.
- Item 3 II/III exige informação de todas as variáveis analisadas. Item 3 III exige mapa de cada elemento utilizado, endereço, observação local declarada pelo autor e fotografias referenciadas no dossiê da execução.
- Precisão usa exclusivamente o nível de confiança do perfil. IC90/95 permanece sem classificação de IC80; amplitude acima da última faixa exige justificativa vinculada ao diagnóstico de mercado do avaliando. Ausência matemática conserva motivo.
- Extrapolação conserva valor/limites amostrais, representação, restrições, fronteira individual e simultânea, valores calculados na fronteira e variações. Nenhuma ultrapassagem vira exclusão automática. Fronteira nula ou fora do domínio permanece indisponível; mínimo amostral zero permite examinar extrapolação acima da fronteira superior, respeitando os fatores do perfil. Limites multiplicativos sobre amostra com valores negativos não são classificados por interpretação inventada.
- Autocorrelação conserva a série de resíduos pré-ordenada pelos ajustados e o procedimento A.2.1.4. Não há teste inferencial de autocorrelação executado: o resultado publica `skipped`, valores nulos e motivo, e exige conferência manual/gráfica registrada.
- Normalidade, homocedasticidade, influência, multicolinearidade, pontos atípicos e comparação clássica/HC3 têm conferência explícita. Um diagnóstico não executado não admite declaração de teste estatístico executado. Não aplicabilidade é decisão manual fundamentada; rejeição exige corrigir a execução. Comparação robusta inconclusiva permanece inconclusiva mesmo após registrar suas limitações.
- HC3 é apoio estatístico, não substituição da inferência clássica nas Tabelas. O motor não publica teste F global robusto; essa ausência e a análise profissional ficam registradas. White não é imposto como obrigação universal.
- Sob Y transformado, o registro exige explicação do estimando e das limitações da inversão. Smearing e outras retransformações não implementadas continuam recusadas.

## Autoria, persistência e documento

`POST /api/v1/appraisals/{id}/framing-reviews` recebe execução, avaliando, hashes de resultado/snapshot/perfil, identificação profissional declarada, julgamentos dos itens, análises, referências e justificativas condicionais. `GET` preserva todo o histórico. A sessão define autoria e data; campos de autoria enviados pelo cliente são recusados. Referência com sufixo de item só é aceita quando o item existe no perfil.

`executions::frozen_calculation` é a fronteira publicada que resolve e verifica entrada/snapshot selados e interpreta o documento. A revisão usa somente esse documento e suas evidências verificadas. A migration `0003_framing_reviews` acrescenta tabela com RLS obrigatório, leitura por papel, inserção pelo ator autenticado e proibição de update/delete; não modifica a baseline ou a migration de dossiê já existentes.

`framingReviewId` na adoção seleciona um julgamento exato. Outro avaliando ou execução não pode reutilizá-lo. O DOCX conserva grau/pontos, precisão e motivo, observado e mínimos dos itens automáticos, referências/justificativas, mapa da identificação amostral, execução/estatísticas/motivos dos diagnósticos, série pré-ordenada, comparação HC3 e identificação/hashes da revisão. Uma adoção sem julgamento permanece explicitamente pendente no documento; os portões completos de fechamento pertencem à #609.

Alterar/restaurar o caso não reescreve execução, julgamento, decisão ou relatório existentes. Resultados históricos sem esse dossiê continuam históricos e exigem nova execução para a conferência nova. Identificação profissional permanece declarada, sem verificação em conselho. Implementação e registro de julgamento não constituem homologação, aprovação institucional do método ou claim de conformidade.

## Prova local

As quatro fronteiras de TDD foram confirmadas pelo usuário: saída pública do motor, gravação/leitura pela API Rust/Supabase, jornada da interface e composição documental. Os testes falharam antes das respectivas implementações/correções.

Os casos independentes e suas fronteiras verificam hash/perfil, limiares personalizados, IC80/90, estimativas de fronteira, limites de 15%/20%, proibição de representação/interpolação, múltiplos avaliandos, ausência legítima de inferência e preservação documental. O caso OLS trabalhado usa `yhat = 2,2 + 0,6 x`, IC80 da média `[3,34490226; 4,65509774]` em `x = 3` e fronteira `yhat = 5,2` em `x = 5`.

O teste adicional de integridade mostrou que `-0,0` na evidência de fronteira mudava o hash após armazenamento JSONB. A evidência nova normaliza somente o sinal dos escalares zero antes do selamento; valores não nulos mantêm a precisão original e registros históricos não são rehashados. O teste falhou antes da correção e passou depois, junto dos demais casos de enquadramento.

A prova integrada usa dados sintéticos em projeto Docker separado:

```powershell
$env:PUBLIC_URL='http://127.0.0.1:8092'
# Override de portas: database/mailpit sem portas públicas; web 127.0.0.1:8092:8080.
docker compose --env-file .env.local -p aimob-framing-605-final -f compose.yaml -f infra/supabase/framing-proof.yaml up -d --build --wait --wait-timeout 180
docker compose --env-file .env.local -p aimob-framing-605-final -f compose.yaml -f infra/supabase/framing-proof.yaml exec -T api aimob bootstrap
$env:AIMOB_TEST_BASE_URL='http://127.0.0.1:8092'
bun scripts/runtime/framing-smoke.mjs
```

Os quatro grupos da prova passaram: julgamento/autoria/selos; recusas de referência inexistente, adulteração, omissão, autoria forjada e tenant/papel; preservação do histórico e da revisão em adoção/DOCX/PDF-A; e graus I/II/III, variável analisada ausente, IC90, Y logarítmico e requisitos adicionais de Grau III. A verificação de grau III inclui recusa de adoção divergente da estimativa central. O cliente também lê os resultados pelos codecs Effect. Os artefatos sintéticos estão em `output/framing-605/` (ignorado pelo Git); o PDF/A foi validado por veraPDF 1.28.2 e as três páginas foram conferidas visualmente.

Foram executados com sucesso `bun run test`, `bun run typecheck`, `bun run lint` e `bun run build`; a suíte completa incluiu 9 testes da campanha de referências e 515 testes web. Depois das correções finais das fronteiras de zero, a suíte completa e os três demais gates foram repetidos e passaram; a fronteira do motor possui oito casos de enquadramento. A campanha atualiza somente a identidade esperada na preparação para v5; seus oráculos numéricos e hashes de referências independentes não foram reescritos. GitHub Actions não foi utilizado.

Uma tentativa da suíte global executou biblioteca Rust antiga em cache; limpar somente os artefatos de `aimob-engine`/`aimob-runtime` e recompilar corrigiu essa divergência. As falhas seguintes identificaram expectativas de preparação ainda em v4; a atualização explícita para v5 corrigiu o teste de compilação e a campanha.

As validações do checkout compartilhado incluíram alterações paralelas de importação de amostra. O recorte desta issue foi capturado separadamente e exclui essas alterações como mudanças novas, inclusive nos arquivos compartilhados. Os commits da #614 que avançaram a branch durante a execução foram preservados como antecedentes da #605. Os projetos AIMOB existentes não foram substituídos ou resetados.

## Revisão em dois eixos

**Padrões:** uma violação de ownership (leitura direta das tabelas de execução) e um possível smell (ordenação dos graus duplicada) foram corrigidos com `FrozenCalculation` e `FoundationGrade`. A rechecagem não identificou regressão material ou nova violação de código; a descrição corrente do README dos perfis também foi alinhada à v5.

**Especificação:** três achados foram corrigidos: identificação incompleta de variáveis para item 3 II, sufixo de referência inexistente e omissão da evidência conferida no documento. A rechecagem não identificou pendências materiais. Esta revisão e a prova sintética não substituem a qualificação profissional/institucional prevista na #610.

Os dois eixos também reexaminaram as correções finais de sinal de zero e de mínimo amostral zero, sem identificar regressões materiais.

## Recorte de publicação

A branch `agents/605-enquadramento-profissional` publica somente as mudanças da #605. A preparação começou sobre `main` em `f9eeee79`, com reaplicação dos dois commits próprios e resolução do import do Workbench. Nessa worktree, `bun run test`, `bun run typecheck`, `bun run lint` e `bun run build` passaram; a suíte web contou 513 testes. A prova `framing-smoke.mjs` também passou sobre o runtime construído dessa worktree.

Durante a preparação, a #614 foi integrada por outro PR (#631), e `main` avançou para `4a077ee5`. O rebase preservou os imports dos dois módulos e manteve o PR restrito à #605. Antes deste registro documental, a árvore resultante era `9fa8fb138ab4dff0fc038b51b24fd3470595240c`, exatamente igual à árvore do commit original `36eb631c`, já validada com 515 testes web e os demais gates/provas descritos acima. A igualdade integral da árvore confirma que a resolução não introduziu comportamento novo.
