# ADR 0013: as transições da onda operacional são atômicas por precondição

- Status: Accepted
- Data: 2026-08-14
- Escopo: AIMOB Urbano, transições de estado dos módulos operacionais persistidos

## Contexto

A #124 tirou os módulos operacionais do `Map` de processo e os pôs em porta com
adaptador Postgres. Com isso, `JobCorrelationService.retryJob` passou a ler o
job, decidir contra `attempts >= maxAttempts` e gravar `attempts + 1` em duas
transações `withTenant` separadas. Duas reexecuções simultâneas liam ambas
`attempts = 0` e gravavam ambas `1`.

Não é regressão: antes da #124 cada instância tinha o seu próprio `Map` e o job
da outra nem era visível. A persistência é o que torna a janela real entre
instâncias — que é a motivação declarada da #92.

O alcance era maior do que a #296 enunciou. `cancelJob` também deriva guarda do
que leu (`!job.cancellable`), e as três transições reafirmavam campos que não são
delas a partir de leituras próprias: o cancelamento regravava `attempts` e
`progressPercent`, o alerta de falha regravava `attempts` e `cancellable`. Duas
consequências que a guarda do contador não cobre:

- um cancelamento que leu `attempts = 0` e comitou depois de uma reexecução
  devolvia o contador a zero, e a linha passava a discordar da trilha de
  auditoria, que registrava a tentativa;
- um alerta de falha que leu a linha antes do cancelamento devolvia o job a
  `failed` com `cancellable: true` — um estado terminal desfeito, e a interface
  voltando a oferecer o cancelamento de um job encerrado.

Havia ainda uma guarda inalcançável: `cancelJob` recusava `status === 'completed'`
e nenhum caminho do serviço grava `'completed'`.

A decisão foi tomada na issue [Decidir a atomicidade das transições de estado da
onda operacional](https://github.com/ale-arc/aimob-privado/issues/296).

## Decisão

1. **A precondição viaja junto da escrita.** A porta de transição aceita
   predicados expressos em domínio — `notTerminal`, `attemptsBelowMax` — que o
   adaptador avalia sobre o estado corrente, na mesma cláusula que filtra a
   organização. Ler, decidir e escrever viram uma instrução só. São predicados, e
   não a regra: quem os cumpre compara estados e números sem saber o que é Dead
   Letter nem o que a recusa significa para quem chamou, e por isso o dublê
   in-memory os reproduz sem duplicar a regra (ADR 0005).
2. **A transição declara o que altera, e nada além.** Campo ausente é campo que
   ela não toca. Reafirmar campo alheio a partir de leitura própria é o que fazia
   uma transição desfazer a outra; cada uma passa a vencer apenas no campo de que
   é dona. Apagar o erro tipado é declaração (`error: null`), não omissão — a
   promessa de que a tentativa nova começa limpa é afirmação do domínio, e não
   interpretação do silêncio.
3. **O contador é somado pela linha.** A precondição sozinha segura o teto, mas
   não a contagem: dois chamadores que leram o mesmo número gravariam o mesmo
   número. Quem soma é o estado corrente, e as duas somas sobrevivem uma à outra.
4. **Estado terminal não é revertido.** `cancelled` e `completed` recusam
   qualquer transição. A lista vive junto do predicado que a nomeia — uma cópia
   por lugar seria a que envelhece calada.
5. **A recusa pelo estado corrente é conflito.** O pedido está bem formado; é o
   estado que recusa. As duas metades da onda respondem o mesmo código, e a
   releitura acontece só no caminho da recusa — os predicados são monótonos, de
   modo que o que falhou na escrita continua falhando quando se relê. Ausência e
   job de outra organização continuam indistinguíveis.
6. **A regra é da onda, e a entrega é do módulo.** `background_jobs` já põe a
   precondição na cláusula do `UPDATE`, mas responde ao perdedor da corrida como
   se o trabalho não existisse. Herdar a regra ali arrasta o ciclo transacional
   de `model_runs`, e por isso é ticket próprio em vez de escopo desta decisão.

## Alternativa considerada e recusada

Uma transação serializável única para ler, decidir e escrever. `withTenant` já
aceita `{ serializable: true }` e repete em `40001`, e o comentário dele diz que
existe exatamente para "leituras que decidem uma escrita a partir do que leram".

A opção não estava disponível como parecia: `withTenant` vive **dentro** de cada
adaptador, e o serviço não tem transação para abrir. Adotá-la exigiria ou um
conceito novo de unidade de trabalho atravessando a porta, ou mover a regra de
Dead Letter para dentro do adaptador — que é a terceira saída da issue, e duplica
a regra entre o Postgres e o dublê contra o desenho de módulos profundos da
ADR 0005. As duas alternativas colapsam numa só, e ela custa mais do que a
precondição resolve.

## Consequências

- O caminho feliz das três transições passa a ser uma consulta em vez de duas: a
  leitura que as abria existia para carregar campos que a transição já não
  reescreve, e a recusa sequencial passou a vir do mesmo caminho da corrida.
- A recusa por estado corrente deixa de ser `400` e passa a ser `409` nesta
  superfície. Nenhum teste fixava o código e o `apps/web` não a consome; a
  divergência que restava era com `background_jobs`, e é ela que fecha.
- A guarda inalcançável de `completed` sai. O estado continua no contrato: ele
  declara o que a superfície admite existir, e removê-lo para resolver um `if`
  seria mudar contrato publicado.
- A contagem de tentativas deixa de aparecer na mensagem de próximo passo. A
  evidência da tentativa é a entrada de auditoria, que lê o contador de volta da
  linha; uma frase que o repita só tem como discordar dele.
- A prova de concorrência real roda contra Postgres, e o CI não sobe banco: a
  suíte de integração da onda operacional pula em toda PR. O que roda em toda PR
  é a asserção sobre a instrução emitida. Fazer o CI subir Postgres é ticket
  próprio, e enquanto ele não existir a prova é local e deve ser declarada como
  tal em cada PR que a toque. *Atualização (2026-08-14, #328): a consequência
  foi removida — o CI provisiona um Postgres descartável pelo runner do próprio
  repositório e executa a suíte em toda PR, reprovando inclusive quando ela
  sairia pulada do relatório; ver `docs/verification/postgres-integration.md`. A
  [#329](https://github.com/ale-arc/aimob-privado/issues/329) estendeu o mesmo passo às demais
  suítes de integração, e unificou os nomes das variáveis de banco.*
