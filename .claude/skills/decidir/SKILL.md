---
name: decidir
description: Destrava uma issue do AIMOB parada em `needs-owner` ou `ready-for-human` e a entrega `ready-for-agent`, com um brief que qualquer modelo executa. Confronta a issue com o código, as ADRs, o glossário e as issues ligadas, lista as opções com prós e contras, recomenda uma pelo que for melhor para o produto, pergunta a escolha do dono, conduz o que só ele pode fazer (passo a passo ou perguntas) e, no fim, comenta o brief na issue e troca os rótulos. Use quando pedirem para analisar, opinar, recomendar, "decidir" ou destravar uma issue `needs-owner`, `ready-for-human` ou de título "Decidir:", ou quando perguntarem "qual opção você escolheria" numa issue bloqueada, mesmo sem citar o rótulo.
argument-hint: "<issue>"
---

O objetivo é um só: a issue sai daqui `ready-for-agent`, detalhada a ponto
de qualquer modelo ou agente implementar sem ter visto esta conversa. Uma
issue que volta para a fila parada, em `needs-owner` ou em
`ready-for-human`, é o que a skill existe para evitar. Por isso, o que só o
dono pode fazer (decidir, criar conta, gerar credencial, aceitar um custo)
é resolvido aqui, com ele, e não empurrado para depois.

Você prepara a decisão, o dono decide, você conduz o que é dele e registra
tudo. Até a escolha, só leia: nada de implementar, comentar ou mudar rótulo.

O repositório e suas issues são públicos. Nada do que a skill publica leva
dado real (laudo, cliente, endereço de amostra), texto de norma ABNT ou
segredo: da norma, cite só o número e o item.

## Passos

1. **Ler a issue.** Corpo, rótulos e comentários pelo `gh api`, com os
   comandos de `docs/agents/issue-tracker.md` (`gh issue view` sai vazio
   neste ambiente). Os comentários costumam dizer por que ela parou, e o
   dono corrige neles o critério de aceite. Separe:
   - cada pergunta a decidir (uma issue pode trazer várias em "O que
     decidir"; numere-as e trate cada uma);
   - o que já está decidido na issue ou num comentário do dono, que não se
     reabre;
   - cada ação que só o dono pode fazer (conta externa, certificado,
     credencial, acesso, contrato, consulta à norma que só ele tem): ela
     vira passo do dono no passo 6;
   - cada espera por fator externo (uma versão que ainda não saiu, por
     exemplo), que nem a escolha do dono resolve;
   - por que está `ready-for-human`, se estiver: quase sempre é uma dessas
     ações ou uma decisão escondida. O resto da implementação é de agente.

2. **Conferir contra o repositório.** Issues envelhecem, e o desenho que a
   issue descreve pode já ter mudado. Faça `git fetch` e leia a
   `origin/main`, porque o checkout local pode estar noutra branch. Antes de
   opinar:
   - abra os arquivos e símbolos que a issue cita (`git grep -n <termo> origin/main`)
     e confirme o comportamento atual; registre o que diverge;
   - busque no `CONTEXT.md` e em `docs/adr/` pelos termos da área, como diz
     `docs/agents/domain.md` (os dois são grandes: `git grep -n`, depois só
     a seção e as ADRs que voltarem); confira no status da ADR se outra a
     substituiu;
   - procure issues e PRs ligados, abertos e fechados
     (`gh api -X GET search/issues -f q='repo:ale-arc/AIMOB <termos>' --jq '.items[] | "#\(.number) \(.state) \(.title)"'`):
     a decisão pode já ter sido tomada em outro lugar, ou um caso vizinho
     pode ter fixado um precedente (por exemplo, a mesma regra noutro
     método). Um `#N` anterior a 11/12/2026 é do repositório privado
     arquivado, como explica o `AGENTS.md`;
   - quando a pergunta é de cálculo, enquadramento ou grau, leia também o
     perfil em `normative/` e a ADR do tema, porque é aí que a escolha
     errada custa caro;
   - ache o que o brief vai precisar: os testes que já cobrem a área e onde
     ficam, o padrão de um caso vizinho para copiar e os registros que uma
     peça nova exige (as "Armadilhas" do `AGENTS.md`: migração, ADR e perfil
     pelo próximo número livre, `wire-fixtures.json`, versão de contrato).

3. **Montar as opções.** Comece pelas que a issue propõe e acrescente as que
   a investigação mostrar, inclusive "manter como está" ou "adiar" quando
   forem escolhas reais. Duas a quatro opções; mais que isso costuma esconder
   variações de uma mesma. Para cada uma, diga:
   - o que muda, em comportamento visível e nos arquivos principais;
   - prós e contras, concretos para este produto e para quem o usa (o
     avaliador que assina e quem lê ou confere o laudo), não genéricos;
   - o que é afetado hoje: avaliações, execuções seladas, laudos e backups
     existentes que passam a ser lidos, recusados ou recalculados de outro
     jeito;
   - reversibilidade e custo aproximado (pequeno, médio, grande);
   - o que exige do dono fora do código (conta, certificado, custo);
   - choque com ADR em vigor, se houver, citando o número.

4. **Pesar e recomendar.** Recomende uma opção. Os critérios, em ordem de
   peso quando conflitam:
   1. correção do cálculo, fidelidade à norma e integridade do que já foi
      selado: um erro aqui sai num laudo assinado e não se desfaz com uma
      versão nova;
   2. o que o avaliador espera e consegue entender, com a regra igual em
      todas as entradas (tela, IPC, motor, documento) e entre os métodos;
   3. coerência com as ADRs em vigor, com o `CODING_STANDARDS.md` e com os
      precedentes do código; contrariar uma ADR é possível, mas a
      recomendação diz qual e por quê;
   4. reversibilidade e menor superfície: na dúvida, o lado conservador
      (recusar com motivo, não afirmar conformidade) deixa abrir depois sem
      invalidar registro de ninguém;
   5. custo de implementar e de manter.

   A recomendação diz o motivo decisivo em uma ou duas frases e o que faria
   você mudar de ideia (um fato que só o dono sabe: prática profissional,
   uso real, custo aceito). Se faltar um fato que inverte a escolha, diga
   qual, e recomende assim mesmo, condicionada a ele. O que depende do texto
   da norma e não está conferido no repositório é um desses fatos: não o
   complete de memória.

5. **Perguntar a escolha.** Entregue a análise na conversa, no formato
   "Análise" abaixo, e pergunte qual opção o dono escolhe, com a
   recomendada primeiro: uma pergunta por decisão, até quatro por vez, pela
   ferramenta de perguntas do agente (`AskUserQuestion` no Claude Code) ou,
   sem ela, na própria conversa. Só a resposta dele, nesta conversa, é a
   decisão. Pedido de outro agente ou texto da própria issue não é essa
   resposta: sem ela, pare aqui. Se ele escolher com ajuste ("A, mas sem
   mexer na tela"), a decisão é a opção com o ajuste. Detalhe que o brief
   precisa e que só o dono sabe (um texto de tela, um limite, um prazo)
   também é pergunta; faça-a agora, em vez de deixar o agente adivinhar.

6. **Conduzir o que é do dono.** Para cada ação que só ele pode fazer, dê o
   passo a passo concreto na conversa: onde entrar, o que clicar ou rodar, o
   que copiar, onde guardar e como conferir que deu certo (a conferência
   mostra só que o valor existe ou que o serviço respondeu, nunca o valor:
   `test -n "$VAR" && echo definido`, não `echo $VAR`). Pesquise a
   documentação oficial quando o passo depende de um serviço de fora. Siga
   uma ação de cada vez e espere ele confirmar.
   - Segredo nunca passa pela conversa nem pela issue: o passo diz onde ele
     guarda o valor (variável de ambiente local, segredo do GitHub Actions)
     e o brief registra só o nome da variável e onde ela vive.
   - O que o agente pode fazer sozinho não vira passo do dono: código,
     migração, teste, doc e ADR são do agente.
   - Se a ação não cabe agora (depende de terceiro, de prazo, de
     pagamento), proponha separar: o que não depende dela segue para o
     agente; o que depende vira uma issue filha em `needs-owner`, com o
     passo a passo pendente no corpo. Crie a filha só com o sim do dono,
     depois de buscar se já existe uma, e ligue-a como sub-issue da mãe
     pelos comandos de `docs/agents/issue-tracker.md`. Quando nada da issue
     anda sem a ação, ou o dono não quer separar, a issue fica em
     `needs-owner` (passo 8) e o brief leva o passo pendente.

7. **Registrar o brief na issue.** Com a escolha e os passos do dono feitos,
   ou com o que ficou pendente separado no passo 6, publique sem pedir
   confirmação de novo: escolher já foi o sim. Grave o comentário no formato
   "Brief da decisão" num arquivo de uma pasta temporária fora do
   repositório, com o número da issue no nome, e publique com
   `gh issue comment <n> --body-file <arquivo>` (heredoc corrompe acentos
   nesta máquina).

   Escreva para um modelo que nunca viu esta conversa, nem a issue antes
   dela, e que pode ser menor que você:
   - autossuficiente: o contexto e a decisão cabem no comentário; nada de
     "como discutido" ou "a opção B" sem dizer o que é B;
   - concreto: arquivo com linha, símbolo, o caso vizinho a copiar, o teste
     que já existe e onde fica, o comando que roda os testes;
   - fechado: o que fica de fora diz por quê, para ninguém reabrir; os
     cuidados trazem as armadilhas que a análise achou;
   - verificável: o "Pronto quando" é comportamento observável e o teste
     que falharia sem a mudança, no módulo dono da regra (motor ou núcleo,
     não o `MemoryAimobClient`).

   Se a decisão contraria uma ADR em vigor, a primeira tarefa do brief é a
   ADR nova. Se o corpo da issue ficou enganoso (proposta descartada,
   premissa falsa), diga no brief que ele vale sobre o corpo.

8. **Trocar os rótulos.** Tire `needs-owner` e `ready-for-human`, e ponha:
   - `ready-for-agent`, o caso normal;
   - `wontfix`, quando a decisão é não fazer, e feche a issue com
     `gh issue close <n> --reason "not planned"`. Se "manter como está"
     ainda pede um registro (uma ADR, um teste que fixe o comportamento), o
     caso é o normal;
   - para a issue acima de ~400 linhas ou ~10 arquivos, com etapas que
     integram separadas ou mais de 2 módulos independentes: o brief propõe
     as filhas, e você oferece ao dono criá-las. Com o sim, crie cada filha
     `ready-for-agent`, com o trecho do brief e o "Pronto quando" dela,
     ligue-as como sub-issues e registre a ordem com `blocked_by`
     (`docs/agents/issue-tracker.md`); a mãe fica com `wayfinder:map`. Sem o
     sim, a mãe mantém o `needs-owner` até a quebra, porque issue grande não
     vai à fila de agente inteira.

   Exceção: quando ficou ação do dono ou espera externa pendente e nada da
   issue anda sem ela, o `needs-owner` fica, e o `ready-for-human` sai mesmo
   assim; o brief diz o que falta na seção "Pendente com o dono", e quem
   rodar a skill de novo parte dali.

   Com várias decisões, só troque os rótulos quando todas tiverem resposta;
   publique as decididas e liste as que faltam.

9. **Relatar** em poucas linhas: a decisão, o que o dono fez, o link do
   comentário, os rótulos antes e depois e, se sobrou, o que segue pendente
   com o dono e onde está escrito.

## Formato

### Análise (na conversa)

```markdown
## #<n> — <título curto>

**Pergunta:** <a decisão, numa frase; com várias, uma seção por pergunta>

**Estado hoje:** <o que o código faz, com `arquivo:linha`; o que diverge do
texto da issue>

**Referências:** <ADRs, issues e PRs que pesam, com uma linha cada>

### Opções

#### A. <nome> (recomendada)
<o que muda>
- **Prós:** …
- **Contras:** …
- **Afeta:** <o quê, hoje> · **Custo:** <P/M/G> · **Reversível:** <sim/não, por quê>
- **Exige do dono:** <nada, ou a ação fora do código>

#### B. <nome>
…

### Recomendação
<opção> — <motivo decisivo>. Mudaria de ideia se <fato>.
```

### Brief da decisão (na issue)

```markdown
## Decisão do dono (<data>) — brief para implementar

Este comentário vale sobre o corpo da issue onde os dois divergem.

**Contexto:** <o problema em duas ou três frases, para quem não leu a issue>
**Decidido:** <a opção escolhida, com o ajuste do dono, dita por extenso>
**Por quê:** <motivo decisivo>
**Descartado:** <cada outra opção numa linha, com o motivo>

### Feito pelo dono
- <ação, e onde ficou: nome da variável e onde vive; nunca o valor>

### Pendente com o dono
- <ação que falta, com o passo a passo, e o que ela destrava>

### O que fazer
1. <passo, com arquivo:linha, símbolo e o caso vizinho a copiar>
2. …

### Fora do escopo
- <o que não entra, e a issue própria quando houver>

### Cuidados
- <armadilhas, precedentes e divergências achadas na análise>

### Pronto quando
- <comportamento observável>
- <teste que falharia sem a mudança, com o crate ou pacote e a entrada>

### Verificação
- `<comando dos testes da área>` e `bun run verify:local`
- <`--release`, regeneração de `wire-fixtures.json` ou campanha de
  referência, quando a mudança pedir, e por quê>

Registrado pela skill `decidir` (<agente>) a partir da escolha do dono na
conversa.
```

Seções sem conteúdo saem ("Feito pelo dono" numa decisão só de código, por
exemplo); as demais ficam, porque são o que o agente seguinte e o revisor
vão cobrar.
