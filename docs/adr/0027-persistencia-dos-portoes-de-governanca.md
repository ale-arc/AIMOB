# ADR 0027: a persistência dos portões de governança

- Status: Accepted; persistência em PostgreSQL por organização suspensa pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-28
- Escopo: AIMOB Urbano, os portões de governança (aprovação institucional, release operacional e claim de conformidade, ADR 0001)

## Contexto

A ADR 0001 estabeleceu a taxonomia das promessas normativas e os três portões ordenados de governança: aprovação institucional, release operacional e claim de conformidade. O `CONTEXT.md` os mantém separados por desígnio: a aprovação é a aceitação organizacional do pacote de evidências; o release é a autorização para uso operacional no ambiente e escopo declarados; e o claim é a declaração pública, explícita e limitada ao escopo homologado.

As tabelas correspondentes foram criadas na migração [034_governance_lifecycle.sql](../../infra/database/migrations/034_governance_lifecycle.sql), mas `GovernanceLifecycleService` manteve os três acervos em `Map`s de processo. Reiniciar a aplicação apagava quais aprovações, releases e claims a organização formalizou.

A persistência dos portões de governança tinha como bloqueadores a persistência dos perfis de assurance ([#344](https://github.com/ale-arc/aimob-privado/issues/344)) e dos manifestos de conclusão ([#334](https://github.com/ale-arc/aimob-privado/issues/334)), porque a migração 034 definia chaves estrangeiras para essas tabelas que estavam vazias. Com o fechamento de ambos, este ticket ([#348](https://github.com/ale-arc/aimob-privado/issues/348)) implementa a persistência em PostgreSQL.

## Decisão

1. **Repositório atrás de port e isolamento institucional no banco:**
   Os três acervos passam a ser acessados exclusivamente através da porta `GovernanceLifecycleRepository`, com implementação PostgreSQL (`PostgresGovernanceLifecycleRepository`) e dublê em memória (`InMemoryGovernanceLifecycleRepository`).

2. **Chaves estrangeiras compostas por organização `(organization_id, ...)`:**
   Seguindo a regra da ADR 0014 §6 e da migração 061/067, nenhuma chave estrangeira aponta apenas para `id` global. A migração 070 acrescenta `UNIQUE (organization_id, id)` em `assurance_profiles` e alarga as referências em `institutional_approvals`, `operational_releases` e `conformity_claims` para chaves compostas sobre `(organization_id, appraisal_id)`, `(organization_id, assurance_profile_id)`, `(organization_id, manifest_id)`, `(organization_id, approval_id)` e `(organization_id, release_id)`.

3. **Escopo dos selos por organização:**
   Os selos de integridade (`approval_hash`, `release_hash` e `claim_hash`) deixam de ser restritos por unicidade global e passam a ser únicos por organização (`UNIQUE (organization_id, ...)`). O selo é a identidade do conteúdo dentro do tenant que o produziu.

4. **Imutabilidade e ciclo de suspensão:**
   - A aprovação institucional é estritamente append-only: uma vez registrada (concedida ou rejeitada), nenhuma coluna se move e linhas não podem ser removidas.
   - O release operacional e o claim de conformidade admitem mutação restrita a `status` (transição para `suspended` ou `revoked`), `suspension_reason` e `suspended_at`. O `DELETE` é integralmente rejeitado por gatilho.
   - Os cálculos de selo (`calculateOperationalReleaseHash` e `calculateConformityClaimHash`) cobrem o conteúdo emitido no ato e não incluem os campos mutáveis de status/suspensão (ADR 0014 Emenda 2), garantindo que a conferência de selo na leitura (`assertSealed`) não acuse falso positivo de adulteração em registros legitimamente suspensos.

## Consequências

- Os três portões de governança sobrevivem ao restart da aplicação com o mesmo encadeamento e estado.
- A integridade referencial é garantida pelo banco de dados no nível de tenant, impedindo referências cruzadas entre organizações.
- A conferência de selo na leitura protege contra adulteração externa sem quebrar a suspensão material de governança.
