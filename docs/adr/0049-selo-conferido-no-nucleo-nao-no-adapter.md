# ADR 0049: O selo é conferido no núcleo, não no adapter

- Status: Accepted
- Data: 2026-12-11
- Issues: [#851](https://github.com/ale-arc/aimob-privado/issues/851) (fatias #852–#856)

## Contexto

O `CONTEXT.md` define **Selo** como conferido na leitura, nunca presumido. Depois da #811, a persistência é feita de repositórios do dono, e eles devolvem registros do domínio sem conferir nada. Cada leitor do serviço decide se recalcula o hash, e decide de jeitos diferentes.

Na mesma `seal_revision`, quatro validadores recebem três leitores de execução com garantias diferentes, e um deles lê a entrada sem conferir o `input_hash`. A `Withdrawal::verify` das fontes de fator não tem chamador. O adapter SQLite das fontes compara o hash guardado no JSON com o da coluna, mas não recalcula nada. A conferência está espalhada por cerca de vinte pontos do núcleo, e o defeito aparece justamente onde o chamador escolheu o leitor errado.

As alternativas consideradas:

- **Cada adapter promete devolver o registro conferido**, e as suítes de `conformance/` cobram isso. Recusada. Hoje existe um adapter só (`SqliteStore`), e integridade é regra de domínio. Cada adapter futuro, como um Postgres se a ADR 0040 voltar, teria de reimplementar a regra, e uma regra de domínio passaria a depender da correção de quem só guarda bytes.
- **Um módulo do núcleo entre o serviço e o store, cobrado por disciplina**: o serviço só deixaria de chamar `self.store` para ler. Recusada. É a mesma confiança no chamador que produziu as lacunas atuais.
- **Conferir também os vínculos entre registros na leitura**, por exemplo ler uma decisão e já conferir o cálculo congelado dela. Recusada. Cada leitura puxaria outras em cascata, o custo ficaria imprevisível e o dono do vínculo perderia a própria regra.
- **Conferência no núcleo, exigida por tipo.** Escolhida.

## Decisão

1. **O adapter devolve um registro bruto.** É o conteúdo lido e o selo gravado, numa forma que o domínio não consegue usar. O adapter não recalcula nem compara hash.
2. **A leitura selada é o único caminho do registro bruto ao registro do domínio.** Ela fica no núcleo, recalcula o hash e recusa o registro que diverge. Código do serviço que tente pular a conferência não compila.
3. **Um corpo selado por tipo.** Cada tipo selado declara uma vez o corpo que entra no selo, e selar na escrita e conferir na leitura usam essa mesma declaração.
4. **A leitura confere só o selo do próprio registro.** O vínculo com outro registro continua com o dono dele, que passa a receber registros já conferidos.
5. **Na execução, duas leituras.** A **execução** traz o registro e o selo do resultado, sem payload. O **cálculo congelado** traz entrada, snapshot e resultado. O serviço não tem acesso ao payload cru.
6. **O resultado é binário por ora.** Um registro confere ou é recusado. A distinção entre selo superado e adulteração (ADR 0035) fica para depois, e quando vier entra só na leitura selada.
7. **Fora do escopo:** o laudo, cujo artefato o `BlobStore::get` já confere byte a byte e cuja montagem é vínculo; e a referência de evidência, que não tem selo próprio e é comparada por igualdade com a revisão selada.

## Consequências

- Um adapter novo implementa os repositórios do dono e passa nas suítes de conformidade sem precisar saber como se calcula um selo.
- Leitura sem conferência deixa de ser possível por esquecimento: o compilador acusa. A prova de que a conferência recusa vem de um teste de integração sobre SQLite real, que adultera o corpo por SQL e mantém o hash.
- Cada dono migra numa fatia própria (#852–#856). Enquanto as fatias não terminam, os donos ainda não migrados continuam com a conferência no serviço.
- Divergência num item de uma lista recusa a lista inteira, como já acontece hoje. Mostrar o item como incidente de integridade, sem derrubar a lista, é decisão de interface para outra issue.
  *Atualização (2026-12-11, [#23](https://github.com/ale-arc/AIMOB/issues/23)): a listagem de avaliações deixou de recusar a lista inteira. `RawAppraisal::verify_listed`, na própria leitura selada, devolve o item conferido ou o incidente de integridade com a identidade da avaliação e o motivo, sem o conteúdo lido. Abrir a avaliação divergente continua recusando. As demais listas, o histórico de revisões incluído, seguem a regra original.*
  *Atualização (2026-12-11, [#74](https://github.com/ale-arc/AIMOB/issues/74)): o histórico de revisões também. `RawAppraisalRevision::verify_listed` devolve a revisão conferida ou o incidente com o número da revisão e o motivo, pela mesma conversão de divergência em incidente que a listagem de avaliações usa. Ler o documento da revisão divergente (dossiê, execuções sobre ela) continua recusando. As demais listas seguem a regra original.*
  *Atualização (2026-12-11, [#115](https://github.com/ale-arc/AIMOB/issues/115) e [#75](https://github.com/ale-arc/AIMOB/issues/75)): as listas de execuções, enquadramentos, decisões e fontes de fator também, pela mesma conversão. A execução é incidente pelo próprio resultado ou pela revisão em que rodou, isto é, quando `get_execution` a recusaria. Abrir o registro divergente continua recusando, e continua recusando o que deriva uma regra do conjunto inteiro (estado de conclusão, cópia de enquadramento, busca anterior sobre a mesma amostra). As listas de juízos da amostra, de memórias de fatores e de laudos seguem a regra original.*
  *Atualização (2026-12-12, [#132](https://github.com/ale-arc/AIMOB/issues/132)): as listas de laudos e de memórias de fatores também. O laudo segue fora da leitura selada: quem confere a montagem e a decisão dele é o serviço, e a mesma conversão faz o incidente. A cópia de enquadramento passou a ler só a origem, e a recusa por uma execução divergente do conjunto a nomeia. Um corpo que não é JSON chega do adapter como `null`, que nenhum selo gravado confere, e por isso é divergência daquele registro. Só a lista de juízos da amostra segue a regra original.*
- Revisões de arquitetura não devem propor de novo que a conferência vá para o adapter ou para a suíte de conformidade.
