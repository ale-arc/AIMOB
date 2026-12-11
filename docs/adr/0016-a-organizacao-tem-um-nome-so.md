# ADR 0016: a organização tem um nome só

- Status: Accepted
- Data: 2026-08-15
- Escopo: AIMOB Urbano, tabela `organizations`, bootstrap operacional e seletor da organização da sessão

## Contexto

`organizations` tinha duas colunas de nome. `name` existe desde a migração 001 e
é `NOT NULL`; é a que o bootstrap operacional
grava com o que o operador digitou em `--name`, documentado ali como "nome de
apresentação da organização". `display_name` foi acrescentada pela 012, copiando
`name` nas linhas que já existiam e ganhando o `DEFAULT 'Organização'` para as
seguintes.

As duas nunca foram reconciliadas. Nenhuma borda jamais escreveu `display_name`:
não há tela nem comando que renomeie uma organização, e o bootstrap grava apenas
`name` e `slug`. Mas quem exibia o nome lia `display_name` — a função
`session_organization_memberships` da 052, que o resolver da organização da sessão
atravessa antes de existir organização escolhida, e a `public_report_verification`
da 016. O resultado: toda organização criada depois da 012 se apresentava ao
seletor da sessão como "Organização", e o `409` que pede a escolha listava o mesmo
rótulo tantas vezes quantas fossem as organizações da pessoa — que é justamente a
situação em que o nome importa.

A divergência ficou visível na
[#308](https://github.com/ale-arc/aimob-privado/issues/308), que deixou a implementação em
memória fiel ao nome do bootstrap; com banco, o mesmo caminho continuava exibindo
o rótulo padrão. A decisão foi tomada na issue [A organização nascida do bootstrap
se apresenta pelo nome que o operador
deu](https://github.com/ale-arc/aimob-privado/issues/342).

## Decisão

1. **Uma coluna de nome, e ela é `name`.** A migração 062 derruba `display_name` e
   reescreve as duas funções que a liam para lerem `name` — entre elas
   `session_organization_memberships`, a porta estreita que a
   [ADR 0010](0010-organizacao-da-sessao-fora-do-token.md) estabeleceu para o
   bootstrap da sessão. O que muda ali é a coluna lida, não a porta nem o motivo
   dela: a decisão da 0010 permanece de pé. Enquanto as duas
   colunas coexistissem, qualquer correção seria uma cópia a mais a ser mantida em
   dia: bastaria uma borda futura escrever uma e esquecer a outra para o defeito
   voltar em silêncio, e nada no schema o denunciaria. `name` é a coluna que
   sobrevive porque é a que o único ato que nomeia organizações — o bootstrap —
   grava, e porque é `NOT NULL` desde a 001: nenhuma organização nasce sem nome
   exibível, sem que ninguém precise lembrar de preencher nada.
2. **As organizações já criadas têm o nome restaurado, pelo próprio colapso.**
   `display_name` só podia estar em dois estados — igual a `name`, nas linhas
   anteriores à 012, ou o rótulo padrão, em tudo o que nasceu depois. Não havia
   como estar em um terceiro: nenhuma borda a escrevia. Colapsar as duas colunas
   em `name` devolve a toda organização o nome que o operador digitou, e não
   descarta nome nenhum que alguém tenha escolhido — não havia como escolher
   outro. Por isso a migração não precisa de `UPDATE` de restauração: a restauração
   é o próprio `DROP COLUMN`.
3. **A coluna de saída da verificação pública continua se chamando
   `organization_display_name`.** É o nome pelo qual a organização se apresenta a
   quem verifica um laudo, e o contrato `ReportVerification` já o publica assim.
   O que muda é de onde ele vem, e não o que ele significa.
4. **O rótulo de fachada em memória permanece, e passa a estar dito por que.** O
   armazenamento em memória dos vínculos tem um nome de fachada — o mesmo
   "Organização" — para o vínculo numa organização que ninguém nomeou, justificado
   à época por ser "o que o banco devolveria". Depois desta decisão o banco não
   devolve isso de organização nenhuma, e a justificativa cai: com banco, um
   vínculo assim nem nasce, porque `role_assignments` referencia `organizations`.
   O remendo fica assim mesmo, e o comentário passa a dizer que é remendo. Retirá-lo
   do lado da leitura — fazendo o resolver ignorar o vínculo sem nome, como o `JOIN`
   da 052 ignoraria — trocaria um rótulo feio por um sumiço: quem tivesse ali seu
   único vínculo passaria de um seletor exibindo "Organização" para um `403` do
   `SessionOrganizationResolver`, que recusa credencial sem vínculo nenhum. Fechar a
   infidelidade de verdade é exigir o nome na **escrita**, onde o banco a exige — o
   que muda o contrato do armazenamento que a #308 estabeleceu, e é trabalho de uma
   decisão própria, não desta.

## Alternativas consideradas e recusadas

**Fazer o bootstrap gravar as duas colunas.** É a mudança de uma linha, e deixa de
pé exatamente o que produziu o defeito: duas colunas com o mesmo dado, mantidas em
dia por disciplina de quem escreve, sem nada que denuncie a divergência quando ela
voltar. Também não decidiria nada sobre as organizações que já existem.

**Manter as duas colunas e restaurar por `UPDATE ... SET display_name = name`.**
Mesma objeção, com o agravante de precisar de um critério para decidir quais linhas
restaurar (`WHERE display_name = 'Organização'`?) — e esse critério confundiria a
organização que se chama mesmo assim com a que nunca foi nomeada.

**Derrubar `name` e manter `display_name`.** Preservaria menos: `display_name` é a
coluna que carrega o rótulo genérico, e mantê-la exigiria restaurar linha a linha
antes de qualquer coisa. `name` já contém, em toda organização, o nome digitado.

## Consequências

- `organizations.display_name` não existe mais. Quem consultava a coluna
  diretamente (relatórios operacionais, consultas manuais) passa a ler `name`.
- A migração 062 reescreve `session_organization_memberships` e
  `public_report_verification`, e a ordem dentro dela é obrigatória nos dois
  sentidos. O PostgreSQL não registra dependência entre uma função e as colunas
  que o corpo dela lê: o `DROP COLUMN` passa calado e quem descobre a queda é a
  próxima chamada — por isso as duas precisam ser reescritas na mesma migração. E
  precisam vir antes da queda, porque o corpo de uma função `LANGUAGE sql` é
  analisado na criação (`check_function_bodies`, ligado por padrão): depois do
  `DROP COLUMN`, uma função que lesse a coluna derrubada nem chegaria a ser criada.
- O seletor da organização da sessão passa a exibir nomes distintos onde exibia o
  mesmo rótulo repetido. Para quem administra duas organizações, é a diferença
  entre escolher e adivinhar.
- A prova do nome exibido deixa de ser a da coluna gravada e passa a ser a do
  caminho inteiro: o spec de integração PostgreSQL do bootstrap cria a
  organização e a lê pela mesma porta estreita que a sessão atravessa.
- O ambiente local de modo `headers` (`infra/database/dev-seed.sql`) já gravava só
  `name`; a organização de demonstração passa a se apresentar pelo nome que o seed
  lhe deu, sem alteração no arquivo.
