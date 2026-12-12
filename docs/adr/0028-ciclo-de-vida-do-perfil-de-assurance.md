# ADR 0028: o ciclo de vida do perfil de assurance

- Status: Accepted; persistência em PostgreSQL, papéis e escopo por organização suspensos pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-29
- Escopo: AIMOB Urbano, ciclo de vida e linhagem do perfil de assurance (`AssuranceProfile`, ADR 0004)

## Contexto

O `CONTEXT.md` e a [ADR 0004](0004-method-homologability-evidence.md) definiram que o perfil de assurance possui ciclo de vida `draft`, `active`, `superseded` ou `withdrawn`, e que `active` apenas indica que ele é o perfil corrente da linhagem — não constituindo, por si só, homologabilidade, aprovação, release ou claim.

Ao persistir o acervo de perfis de assurance ([#344](https://github.com/ale-arc/aimob-privado/issues/344)), constatou-se que esse ciclo de vida existia apenas na prosa e não no código: `assuranceProfileSchema` não continha o campo, a migração [033](../../infra/database/migrations/033_assurance_profiles.sql) possuía apenas `derived_status IN ('homologable','not_approved')` (que é o resultado derivado da matriz de exigências, e não o ciclo de vida), e nenhum caminho do serviço movia estados de ciclo de vida. A #344 preservou a divergência em vez de inventar colunas em um ticket de persistência de adaptador.

A [issue #362](https://github.com/ale-arc/aimob-privado/issues/362) foi aberta para decidir o ciclo de vida do perfil de assurance como dado: fixar a definição de linhagem, os estados e transições válidas, quem move cada transição, o que a `active` impede, a relação ortogonal com a homologabilidade e com os portões da [ADR 0001](0001-normative-claim-taxonomy-and-profile-governance.md) / [ADR 0027](0027-persistencia-dos-portoes-de-governanca.md), e a forma persistida no banco de dados.

## Decisão

### 1. Definição da linhagem e unicidade do perfil ativo

A **linhagem** de um perfil de assurance é definida pela coordenada canônica `(organization_id, appraisal_id, subject_id)` — a sequência temporal e evolutiva de revisões de um avaliando dentro de um caso de avaliação.

Cada linhagem admite **no máximo um** perfil no estado `active` simultaneamente. Dois perfis da mesma linhagem não podem estar `active` ao mesmo tempo. Essa restrição é garantida no banco de dados por um índice único parcial:

```sql
CREATE UNIQUE INDEX assurance_profiles_active_lineage_idx
  ON assurance_profiles (organization_id, appraisal_id, subject_id)
 WHERE lifecycle_status = 'active';
```

Perfis de avaliandos distintos ou de casos distintos possuem linhagens independentes.

### 2. Estados e diagrama de transições do ciclo de vida

O ciclo de vida possui exatamente quatro estados canônicos:

```text
       ┌──────────┐
       │  draft   │
       └────┬───┬─┘
            │   │
  activate  │   │ withdraw
            ▼   │
       ┌────────┴─┐         supersede (atômico na escrita do sucessor)
       │  active  ├─────────────────────────────────────────────────┐
       └────┬─────┘                                                 │
            │                                                       │
   withdraw │                                                       ▼
            ▼                                                 ┌────────────┐
       ┌──────────┐                                           │ superseded │
       │withdrawn │                                           │ (terminal) │
       │(terminal)│                                           └────────────┘
       └──────────┘
```

1. **`draft`**: rascunho de perfil em elaboração, permitindo compor progressivamente as evidências e requisitos antes da ativação.
2. **`active`**: o perfil corrente e vigente da linhagem.
3. **`superseded`**: perfil histórico que foi sucedido por uma revisão posterior mais recente da mesma linhagem. É **estado terminal imutável**.
4. **`withdrawn`**: perfil retirado/revogado explicitamente devido a vício material, descarte de rascunho ou decisão técnica formal. É **estado terminal imutável**.

### 3. Autoria, permissões e pré-condições de transição

1. **Criação e nascimento:**
   - Na submissão completa padrão (`createProfile`), o perfil nasce diretamente como `active`, supersedendo atomicamente o perfil predecessor ativo da mesma linhagem (se houver).
   - O chamador pode opcionalmente declarar a intenção de registrar o perfil como `draft`.
2. **Ativação (`draft` → `active`):**
   - Ator: Membro autenticado com papel `evaluator` ou `administrator` na organização do caso.
   - Efeito: Move o rascunho para `active` e supersede atomicamente o antecessor ativo da linhagem.
3. **Supersessão (`active` → `superseded`):**
   - Ator: A própria plataforma/repositório, de forma atômica durante a escrita ou ativação de uma nova revisão da linhagem.
   - Pré-condição: **Monotonicidade estrita da revisão.** A nova revisão deve ser superior à do predecessor ativo (`successor.revision > predecessor.revision`). Tentativa de ativar revisão inferior ou igual colide em conflito (`409 Conflict`).
4. **Retirada (`draft` → `withdrawn` ou `active` → `withdrawn`):**
   - Ator: Membro autenticado com papel `evaluator` ou `administrator`.
   - Pré-condição: Justificativa técnica obrigatória de no mínimo 10 caracteres não-brancos (`withdrawn_reason`), gravando o instante `withdrawn_at` e registrando evento na trilha de auditoria do dossiê (`assurance_profile.withdrawn`).

### 4. Relação com a homologabilidade derivada e com os portões da ADR 0001 / ADR 0027

`lifecycle_status` (ciclo de vida na linhagem) e `derived_status` (homologabilidade derivada das exigências) são dimensões ortogonais e não são lidas uma no lugar da outra:

1. **`derived_status` (`homologable` ou `not_approved`)** é uma conclusão derivada e calculada deterministicamente a partir da matriz de requisitos, artefatos e contratos.
2. **`lifecycle_status` (`draft`, `active`, `superseded`, `withdrawn`)** é a posição do registro na governança da linhagem do avaliando.
3. Um perfil pode estar no estado `active` com `derived_status = 'not_approved'` (por exemplo, como perfil corrente enquanto pendências técnicas são resolvidas).
4. **Portões de Governança (ADR 0001, ADR 0004 e ADR 0027):**
   - Os gates de `OperationalRelease` e `ConformityClaim` exigem a conjunção estrita:
     ```typescript
     lifecycle_status === 'active' && derived_status === 'homologable'
     ```
   - Um perfil `superseded` entra no acervo histórico imutável: aprovações, releases e claims passados permanecem como registros históricos válidos para reprodução, mas não sustentam novos releases operacionais ou claims de conformidade vigentes.
   - A transição para `withdrawn` constitui alteração material e dispara a suspensão formal de releases e claims vinculados àquele perfil no módulo de governança (`GovernanceLifecycleService.suspendGovernanceForMaterialChange`).

### 5. Forma persistida no PostgreSQL, imutabilidade e cálculo do selo

Seguindo a convenção da ADR 0014 §1 e ADR 0027 §4:

| Acervo | Tabela | Chave primária | Unicidade adicional | Append-only / Mutabilidade |
| --- | --- | --- | --- | --- |
| Perfil de assurance | `assurance_profiles` | `id` | `(organization_id, appraisal_id, subject_id, revision)`; `(organization_id, profile_hash)`; `UNIQUE (organization_id, id)` | Mutação restrita às colunas do ciclo de vida |

1. **Colunas adicionadas à tabela `assurance_profiles`:**
   - `lifecycle_status text NOT NULL DEFAULT 'active' CHECK (lifecycle_status IN ('draft', 'active', 'superseded', 'withdrawn'))`
   - `superseded_by text`
   - `withdrawn_reason text`
   - `withdrawn_at timestamptz`
2. **Chave estrangeira com isolamento de tenant (ADR 0014 §6):**
   ```sql
   FOREIGN KEY (organization_id, superseded_by)
   REFERENCES assurance_profiles(organization_id, id)
   ```
3. **Atomicidade da supersessão (ADR 0013 e ADR 0014 §3):**
   A gravação do sucessor ativo executa na mesma transação o `UPDATE` condicional sobre o antecessor:
   ```sql
   UPDATE assurance_profiles
      SET lifecycle_status = 'superseded',
          superseded_by = $successor_id
    WHERE organization_id = $organization_id
      AND appraisal_id = $appraisal_id
      AND subject_id = $subject_id
      AND lifecycle_status = 'active';
   ```
4. **Selo de integridade (`profile_hash`):**
   O selo calculado por `calculateAssuranceProfileHash` cobre exclusivamente os atributos imutáveis do perfil (identidade, organização, caso, avaliando, revisão, escopo, referências de contrato, pacote de evidências, requisitos e instante de criação). Ele **não cobre** `lifecycle_status`, `superseded_by`, `withdrawn_reason` e `withdrawn_at` (ADR 0014 Emenda 2 e ADR 0027 §4). Isso impede que a verificação de integridade na leitura (`assertSealed`) acuse falsos positivos de adulteração quando um perfil for legitimamente superado ou retirado.
5. **Gatilho de imutabilidade restrita:**
   Um gatilho no PostgreSQL proíbe `DELETE` e rejeita qualquer `UPDATE` que tente alterar colunas que não sejam `lifecycle_status`, `superseded_by`, `withdrawn_reason` ou `withdrawn_at`, ou que tente violar as transições de estado permitidas.

### 6. Perfis existentes e backfill

A coluna `lifecycle_status` nasce com `DEFAULT 'active'`. Conforme registrado nas migrações 061 e 070, a tabela `assurance_profiles` não possuía linhas de produção antes da integração com o repositório PostgreSQL; portanto, a introdução das colunas de ciclo de vida não requer rotina de backfill de dados legados.

O `CONTEXT.md` e a ADR 0004 permanecem integralmente válidos: a presente decisão formaliza e viabiliza computacionalmente o modelo de governança previamente descrito na prosa.

## Consequências

### Benefícios

- A ausência do ciclo de vida no modelo de dados é sanada de forma definitiva e alinhada ao `CONTEXT.md` e à ADR 0004.
- A unicidade parcial no banco impede inconsistências concorrentes de múltiplos perfis ativos para o mesmo avaliando.
- A supersessão atômica garante rastreabilidade estrita da linhagem de revisões sem leituras por recência.
- O isolamento multitenant é preservado na chave estrangeira de `superseded_by`.
- A separação entre ciclo de vida e homologabilidade assegura que os portões de governança (ADR 0001 / ADR 0027) decidam sobre bases inequívocas.

### Trabalho posterior

- Implementar as colunas e índices na migração de banco de dados correspondente.
- Atualizar `assuranceProfileSchema` e `calculateAssuranceProfileHash` em `@aimob/contracts`.
- Implementar as transições de ciclo de vida no `AssuranceProfileService`, `AssuranceProfileRepository`, `InMemoryAssuranceProfileRepository` e `PostgresAssuranceProfileRepository`.
- Integrar a checagem de `lifecycle_status === 'active'` nos gates de `GovernanceLifecycleService`.
