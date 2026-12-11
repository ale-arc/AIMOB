# Issue tracker: GitHub

Issues e PRDs deste repositório vivem no GitHub Issues (`ale-arc/AIMOB`). Use a CLI `gh` para todas as operações.

## Convenções

- Criar: `gh issue create --title "..." --body-file <arquivo>`. Para corpo longo, grave o texto num arquivo do scratchpad em vez de passar `--body`.
- Ler: use `gh api`, não `gh issue view`. Neste ambiente `gh issue view` e `gh pr view` saem vazios com exit 0, porque o pager engole a saída.
  - Corpo e campos: `gh api repos/ale-arc/AIMOB/issues/<n> --jq '.number, .title, .state, .body, [.labels[].name]'`
  - Comentários: `gh api repos/ale-arc/AIMOB/issues/<n>/comments --jq '.[] | .user.login + ": " + .body'`. Leia sempre os comentários, porque o dono costuma corrigir ali o critério de aceite.
- Listar: `gh api "repos/ale-arc/AIMOB/issues?state=open&per_page=100" --jq '.[] | select(.pull_request | not) | "\(.number) \(.title)"'`. Some `&labels=<rótulo>` para filtrar.
- Comentar: `gh issue comment <n> --body-file <arquivo>`
- Aplicar/remover rótulos: `gh issue edit <n> --add-label "..."` / `--remove-label "..."`
- Fechar: `gh issue close <n> --comment "..."`

Na PowerShell, um `--jq` com aspas simples internas quebra o parsing dos argumentos (`accepts 1 arg(s)`). Rode pelo Bash ou simplifique a expressão.

## Pull requests como superfície de triagem

**PRs como superfície de solicitação: não.** _(Mude para `sim` se PRs externos devem entrar na fila de triagem; `/triage` lê esta flag.)_

O GitHub usa uma só numeração para issues e PRs. Um `#42` solto pode ser qualquer um dos dois: o campo `pull_request` na resposta de `gh api repos/ale-arc/AIMOB/issues/42` diz qual é.

## Quando uma skill mencionar o tracker

- "Publicar no issue tracker": criar uma issue no GitHub.
- "Buscar o ticket relevante": ler corpo e comentários pelo `gh api` acima.

## Database id

Os endpoints de sub-issue e de dependência recebem o **database id** da issue, não o `#número` nem o `node_id`:

```
gh api repos/ale-arc/AIMOB/issues/<n> --jq .id
```

Passe o id com `-F` maiúsculo. Com `-f` ele vai como string e o endpoint devolve 422 `is not of type integer`.

## Operações de wayfinding

Usadas por `/wayfinder`. O **mapa** é uma issue, e as **issues-filhas** são os tickets.

- **Mapa:** issue rotulada `wayfinder:map`, com as seções Notes / Decisions-so-far / Fog no corpo. Crie com `gh issue create --label wayfinder:map`.
- **Ticket-filho:** issue ligada ao mapa como sub-issue:
  `gh api --method POST repos/ale-arc/AIMOB/issues/<mapa>/sub_issues -F sub_issue_id=<database id da filha>`.
  Rótulo `wayfinder:<tipo>` (`research`/`prototype`/`grilling`/`task`). Sem sub-issues, use uma lista de tarefas no mapa e `Part of #<mapa>` no topo do corpo da filha.
- **Bloqueios:** dependências nativas do GitHub:
  `gh api --method POST repos/ale-arc/AIMOB/issues/<bloqueada>/dependencies/blocked_by -F issue_id=<database id do bloqueador>`.
  Para ler, filtre pelos bloqueadores abertos, porque a lista traz também os já fechados:
  `gh api repos/ale-arc/AIMOB/issues/<n>/dependencies/blocked_by --jq '[.[]|select(.state=="open").number]'`.
  Sem dependências nativas, use uma linha `Blocked by: #<n>, #<n>` no topo do corpo. Um ticket está desbloqueado quando todos os bloqueadores estão fechados.
- **Consulta de fronteira:** liste as filhas abertas do mapa (`gh api repos/ale-arc/AIMOB/issues/<mapa>/sub_issues --jq '.[] | select(.state=="open") | .number'`). Descarte as que têm bloqueador aberto e as que têm responsável. A primeira na ordem do mapa vence. A API não enxerga colisão de arquivo: duas filhas sem seta entre si podem mexer no mesmo arquivo, e isso só aparece lendo os corpos.
- **Reivindicar:** `gh issue edit <n> --add-assignee @me`. É a primeira escrita da sessão.
- **Resolver:** `gh issue comment <n> --body-file <arquivo>` com a resposta, depois `gh issue close <n>`, e por fim acrescente ao Decisions-so-far do mapa um ponteiro para o contexto (resumo e link).
