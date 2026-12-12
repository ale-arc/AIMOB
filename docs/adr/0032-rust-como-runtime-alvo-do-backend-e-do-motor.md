# ADR 0032: Rust como runtime-alvo do backend e do motor do AIMOB

- Status: Accepted; estratégia de migração incremental substituída pela [ADR 0040](0040-reconstrucao-rust-supabase.md); backend servidor e PostgreSQL/PostGIS suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-30
- Escopo: frontend web, backend, execução de métodos, workers, persistência e transição da arquitetura atual

## Contexto

O AIMOB mantém hoje React/TypeScript no frontend, NestJS/TypeScript nos fluxos da aplicação e Python nas implementações numéricas, no worker e na renderização documental. Essa topologia separou responsabilidades e permitiu evoluir o produto, mas obriga a equipe a sustentar dois ecossistemas de backend, contratos cross-runtime e toolchains distintos justamente nas verticais mais críticas.

A simplificação pretendida não é uma reescrita por benchmark de roteamento. O motor atual já atende aos benchmarks representativos e usa bibliotecas numéricas maduras. A decisão busca reduzir a quantidade permanente de linguagens e runtimes mantidos no servidor, concentrar regras e efeitos em módulos profundos e preservar desempenho, segurança de memória, tipagem e consistência operacional no horizonte de longo prazo.

Foram consideradas quatro formas:

- preservar TypeScript no backend e Python no motor, com menor custo imediato, mas sem a consolidação desejada;
- unificar toda a aplicação em TypeScript, perdendo uma base adequada para o núcleo científico;
- adotar Go no backend e no motor, favorecendo simplicidade de implementação e operação, mas exigindo reconstrução semelhante da semântica estatística sobre um ecossistema científico menos adequado ao núcleo do AIMOB;
- adotar Rust no backend e no motor, aceitando maior custo inicial de desenvolvimento em troca de uma única linguagem server-side, segurança de memória e concorrência sem garbage collector e melhor controle dos kernels numéricos.

Redes neurais não participam desta decisão de curto ou médio prazo. Elas são uma capacidade futura e, se priorizadas, exigirão avaliação própria de treinamento, inferência, formatos de artefato e evidências; não justificam introduzir Python nem escolher agora uma biblioteca de aprendizado de máquina.

## Decisão

1. **A arquitetura-alvo usa TypeScript, Rust e PostgreSQL/PostGIS.** TypeScript permanece como linguagem da interface React. Rust passa a ser a linguagem-alvo de toda implementação server-side do produto. PostgreSQL/PostGIS permanece como sistema de registro.

2. **Rust possuirá o backend e o motor.** Ao final da transição, os fluxos de aplicação, autorização, invariantes de domínio, adapters de persistência, processamento assíncrono, fila de trabalho, cálculos matemáticos, inferência estatística e orquestração documental serão implementados em Rust. A escolha de frameworks, bibliotecas numéricas e crates concretos não é feita por esta ADR e requer prova separada.

3. **A interface web não será reescrita em Rust ou WebAssembly.** React e TypeScript permanecem. O objetivo é uma linguagem única no servidor, não uma linguagem única a qualquer custo em todo o produto.

4. **PostgreSQL/PostGIS conserva suas responsabilidades atuais.** Persistência durável, isolamento por organização com RLS, auditoria, fila/outbox e coordenação transacional continuam no banco. A mudança de runtime não autoriza trocar o sistema de registro nem deslocar regras tenant-scoped para estado em memória.

5. **Os módulos e seams da ADR 0005 são preservados.** Ownership de domínio, interfaces estreitas, referências versionadas, hashes e os seams de execução de método e renderização continuam sendo a forma arquitetural. Esta ADR troca progressivamente as implementações que ocupam esses seams; não devolve semântica de método aos consumidores nem cria microserviços por método.

6. **A migração será incremental e substitutiva.** NestJS/Bun e Python permanecem apenas enquanto suas implementações produtivas ainda não tiverem substitutas Rust qualificadas. Cada vertical será portada atrás da mesma interface versionada, validada e então substituída; não haverá rewrite big-bang nem duas implementações permanentes da mesma regra.

7. **Paridade é condição de substituição.** Uma implementação Rust só se torna autoridade após demonstrar, no escopo do método ou módulo, contratos de entrada e saída compatíveis, casos dourados derivados de fonte independente, invariantes, tolerâncias numéricas, diagnósticos, estados de indisponibilidade, hashes, isolamento tenant, desempenho e comportamento de falha. Executar o código Python anterior e copiar sua saída não constitui caso dourado.

8. **Contratos entre frontend e backend permanecem neutros e versionados.** Tipos de transporte para TypeScript e Rust devem derivar de uma descrição canônica verificável ou de vetores de conformidade equivalentes. Decisões de domínio não serão duplicadas em schemas, clientes gerados ou adapters de serialização.

9. **Redes neurais ficam fora do escopo da migração atual.** Nenhuma dependência, runtime ou abstração será introduzida preventivamente para essa capacidade. Quando houver um caso de uso aprovado, uma nova decisão escolherá a implementação com base em requisitos e dados concretos.

## Relação com decisões anteriores

- A [ADR 0005](0005-target-architecture-deep-modules-and-seams.md) permanece vigente quanto a módulos profundos, ownership, interfaces, evidências e seams. Ficam substituídas as partes que fixavam NestJS como runtime-alvo dos fluxos e Python como runtime-alvo permanente dos cálculos e da renderização.
- A [ADR 0020](0020-bun-como-toolchain-javascript-incremental.md) permanece aplicável ao frontend e à operação transitória da implementação atual. Fica substituído seu destino de manter a API permanentemente sob Bun.
- Nenhuma mudança desta ADR altera resultados, manifestos, perfis, execuções ou artefatos históricos. A identidade de uma nova execução continuará incluindo as versões exatas de contrato, ambiente e motor que a produziram.

## Consequências

- O estado-alvo possui duas linguagens de aplicação: TypeScript no frontend e Rust no servidor. SQL, schemas e arquivos de configuração permanecem artefatos declarativos necessários, não runtimes alternativos de regras de domínio.
- Durante a transição haverá temporariamente TypeScript server-side, Python e Rust. Essa complexidade transitória é aceita somente com plano de retirada explícito por vertical.
- A migração do motor estatístico será a parte de maior risco e não poderá ser tratada como tradução sintática. Diagnósticos, inferência robusta, disponibilidade numérica e reprodutibilidade precisam ser requalificados.
- A adoção de Rust não implica microserviços, mudança de banco, WebAssembly no frontend, redes neurais ou escolha imediata de framework.
- Testes, tipagem, linting, formatação e builds da futura workspace Rust deverão compor os gates locais do repositório; esta decisão não reativa GitHub Actions.
