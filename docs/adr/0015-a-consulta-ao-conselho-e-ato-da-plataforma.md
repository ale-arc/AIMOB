# ADR 0015: a consulta ao conselho de classe é ato da plataforma

- Status: Accepted
- Data: 2026-08-14
- Escopo: AIMOB Urbano, módulo `ProfessionalIdentity`, verificação de credencial profissional

## Contexto

`verifyWithApi` chamava-se "verificação via API oficial" e registrava na auditoria
que foi isso que aconteceu, mas o que ela fazia era converter em estado uma
resposta que o próprio chamador havia escrito: `registryQueryStatus` era campo do
corpo da requisição, e a ausência dele valia como `active`. Uma credencial ficava
`verified` porque quem pediu a verificação omitiu o campo.

O `state` daí resultante é o que sustenta ART/RRT, assinatura de manifesto e
publicação de pacote documental — a cadeia inteira de responsabilidade técnica
repousava sobre uma afirmação de quem tinha interesse nela. A seção 2 da ADR 0005
já dizia que este módulo verifica "junto ao conselho competente por ports
externos"; o código nunca teve o port, e a lacuna só ficou visível ao construir a
[#316](https://github.com/ale-arc/aimob-privado/issues/316), que fez um pacote publicado
relatar quando a credencial deixa de sustentá-lo: o relato depende de a credencial
mudar de estado, e a plataforma não perguntava nada a ninguém.

A decisão foi tomada na issue [A consulta ao conselho é ato da plataforma, não
campo de quem chama](https://github.com/ale-arc/aimob-privado/issues/331).

## Decisão

1. **Perguntar é ato da plataforma, atrás de porta própria.** `ProfessionalRegistryPort`
   recebe o que o chamador sabe — quem é a pessoa, que registro ela declara, em
   que jurisdição — e devolve a resposta do cadastro. O que a borda HTTP aceita
   volta a ser só isso: um corpo que envie o veredito é recusado nomeando o campo
   pelo pipe de validação, e não ignorado em silêncio. O adaptador concreto de
   CREA/CAU/CFT continua sendo decisão em aberto (ADR 0005, "Consequências":
   provedores de identidade, assinatura e ART/RRT ainda por decidir); esta
   decisão entrega a porta e um cadastro falso configurável por ambiente, que é o
   que permite exercitar e testar o caminho sem inventar um provedor.
2. **O cadastro falso é um cadastro, não um "sim".** Ele conhece registros, e a
   resposta sai de procurar entre eles o registro consultado. Registro ausente e
   registro cadastrado em outra jurisdição são respostas **derivadas**, nunca
   declaradas — semear `not_found` como situação de um cadastro seria cadastrar um
   registro que afirma não existir. Só `active`, `suspended` e `expired` são
   declaráveis. O que o cadastro responde sobre registro que ele **não** conhece é
   declaração explícita do ambiente, e sem declaração ele responde que não conhece:
   um padrão permissivo devolveria o defeito desta issue deslocado para o `.env`, e
   um ambiente de homologação esquecido verificaria toda credencial que ninguém
   cadastrou. Ali também há só dois desfechos honestos — reconhecer ou não —, e as
   demais respostas do conselho são recusadas na configuração.
3. **A tradução da resposta em estado é única, exaustiva e do contrato.**
   `professionalVerificationStateFromRegistryStatus` é um mapa total das respostas
   do conselho: uma resposta acrescentada ao enum não compila até que alguém decida
   que estado ela sustenta. `suspended` e `expired` chegam ao mesmo estado porque a
   política recusa os dois pela mesma porta, e a diferença entre as duas respostas
   não se perde — ela está na trilha.
4. **Indisponibilidade bloqueia a verificação; não vira estado.** O conselho que
   não responde é erro da porta, e não uma resposta a mais do enum. A verificação
   recusa com `503`, identidade nenhuma é gravada e nada é anunciado a quem depende
   da credencial — o que fica registrado é a consulta sem resposta, nunca um estado.
   Traduzir a própria falha nesse erro é obrigação de cada adaptador, e o contrato
   da porta o diz: uma exceção crua atravessaria a verificação como defeito do
   servidor. O motivo é mais forte do que a simetria com a política fail-closed:
   o identificador da identidade verificada é determinístico por ator e papel, de
   modo que um estado gravado a partir do silêncio **sobrescreveria** a credencial
   antes verificada — quem respondia por um laudo assinado passaria a não
   responder porque um serviço externo caiu, e o pacote publicado seria relatado
   desamparado sem que nenhum conselho tivesse dito nada.
5. **A pergunta e a resposta entram no fato imutável da auditoria.** A trilha da
   verificação guarda o que a plataforma perguntou, a resposta do cadastro, o
   instante em que ela foi dada e o corpo bruto que o adaptador devolveu — não
   apenas o estado a que a plataforma chegou. A consulta sem resposta também é
   registrada, com a razão e o dono do ato. As entradas de auditoria já são
   encadeadas por hash (`eventHash`/`previousHash`), então é ali que a resposta
   fica irreescrevível e reproduzível.

## Alternativas consideradas e recusadas

**Um estado próprio para a indisponibilidade** (`indeterminate`, `unreachable`).
Registrar um estado exige dizer o que ele autoriza, e a resposta honesta seria
"nada" — o que já é o efeito de bloquear, sem acrescentar um valor ao contrato que
toda leitura de credencial passaria a ter de reconhecer. Pior: por ser gravado,
apagaria a credencial anterior, que é justamente o que a decisão 4 evita.

**A resposta bruta como evidência documental da identidade.**
`ProfessionalVerificationEvidence` é evidência **documental**, com `documentRef`,
`sha256` e dupla conferência, e `isProfessionalApproved` a lê para exigir o segundo
conferente da verificação manual. Uma resposta de API não é documento com hash, e
pendurá-la ali faria as exigências do caminho manual valerem sobre o caminho da
consulta — ou obrigaria a distingui-los com condicionais dentro da autoridade que
hoje decide sem elas. O fato imutável que a auditoria já sela responde à mesma
pergunta sem misturar os dois vocabulários.

**Falhar o boot em produção enquanto o adaptador real não existir**, como
`parseIdentityProviderConfig` faz com o provisionamento. Ali a configuração
ausente é esquecimento; aqui o adaptador não existe por decisão em aberto, e
derrubar o boot pararia toda a plataforma por uma superfície só. A porta segue o
padrão de `UNREACHABLE_TOKEN_VERIFIER`: em produção ela recusa quando alcançada,
com a razão dita, e a verificação manual com dupla conferência continua sendo o
caminho que existe.

## Consequências

- A borda `POST /appraisals/:id/professional-identity/verify-api` deixa de aceitar
  `registryQueryStatus`. Um cliente que o enviava passa a receber `400` nomeando o
  campo. Nada em `apps/web` o enviava.
- A verificação por API passa a ter um desfecho novo, `503`, que antes não existia
  nesta superfície. Ele não é recusa da credencial: repetir a requisição depois é
  a ação correta, e a credencial que já existia permanece intacta.
- Em produção, verificar credencial por API responde `503` enquanto o adaptador
  real não for decidido. É a mesma capacidade que a plataforma tinha antes — o que
  havia era a aparência dela.
- Os testes que precisavam de uma credencial reprovada passam a declarar o
  registro que o conselho suspendeu ou desconhece, em vez de enviar o veredito.
  Eles exercitam o mecanismo real: o cadastro muda de resposta, e a plataforma
  reconsulta.
- A trilha de verificação cresce: cada evento carrega a pergunta e a resposta. É o
  que permite auditar depois por que uma credencial concluiu o que concluiu, e
  distinguir uma suspensão de uma anuidade vencida.
