# ADR 0021 — Duas ordens de canonicalização

**Data:** 2026-08-23  
**Status:** accepted  
**Contexto da decisão:** issue #247; follow-up do PR #221 (consolidação da #213).

## Contexto

O pacote `@aimob/contracts` exporta duas funções de canonicalização JSON que
reordenam chaves recursivamente antes de serializar e hashear. Elas diferem
apenas na ordem de comparação das chaves:

| Função | Ordem | Consumidores |
|---|---|---|
| `canonicalizeUtf16` (`hash.ts`) | `.sort()` nativo — unidades de código UTF-16 | Cadeia verificável de auditoria, hashes de evento selado, hashes internos dos módulos de contratos (assurance-matrix, conclusion-pipeline, governance-lifecycle, etc.) |
| `canonicalizeUtf8Ordinal` (`canonical.ts`) | Pontos de código UTF-8 via `compareUtf8Ordinal` | `inputHash` da execução, snapshot da amostra, hash da escolha de modelo, fingerprint de jobs |

As duas ordens concordam para chaves puramente ASCII, mas divergem quando há
caracteres acentuados ou fora do BMP. Como ambas alimentam hashes gravados,
trocar a ordem de qualquer uma exige migração de todos os hashes que ela
produziu.

## Decisão

1. **As duas ordens coexistem.** Não há "unificação" pendente. Cada uma é
   contrato deliberado do domínio que a usa.

2. **Os nomes dizem a ordem.** `canonicalizeUtf16` e `canonicalizeUtf8Ordinal`
   são explícitos o bastante para que autocomplete não troque um pelo outro sem
   intenção. O nome antigo `canonicalize` (sem qualificador) foi aposentado.

3. **A ordem UTF-16 da auditoria é inalterável sem migração.** A cadeia
   verificável hasheia o `canonicalPayload` com `.sort()` nativo desde a
   primeira linha gravada. Reordenar quebraria o `payloadHash` e o `eventHash`
   de todo elo existente, exigindo migração incremental com janela de
   convivência. Enquanto isso não for necessário, a ordem permanece.

4. **A ordem UTF-8 ordinal da identidade da execução é inalterável sem
   migração.** O `inputHash` amarra a execução ao seu insumo e é conferido na
   reprodução. Reordenar produziria identidade diferente para a mesma execução.

## Consequências

- **Consumidor novo** de canonicalização escolhe a função pela família de hash
  que alimenta: auditoria → `canonicalizeUtf16`; identidade de execução ou
  snapshot → `canonicalizeUtf8Ordinal`.

- **Migração futura** (se algum dia decidida) cria identidade nova para os
  hashes afetados e convive com a anterior até esgotar o período de transição.
  Não é prevista nem planejada.

- **Módulo `canonical-json.ts`** (`apps/api/src/common/`) é um terceiro
  canonicalizador que valida surrogates e usa `compareUtf8Ordinal` — dedicado a
  perfis normativos e políticas estatísticas. Ele não é exportado pelo barrel de
  contratos e não participa desta decisão.
