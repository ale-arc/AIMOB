# ADR 0001: taxonomia de claims normativos e governança de perfis

- Status: Accepted
- Data: 2026-08-01
- Escopo: AIMOB Urbano, NBR 14653-1 e NBR 14653-2

## Contexto

O AIMOB precisa distinguir regras automatizadas, enquadramentos candidatos, responsabilidade profissional, aprovação organizacional e linguagem pública. A linha de base normativa e o protocolo de homologação já definiram que nenhuma dessas etapas isoladamente homologa o produto ou autoriza dizer que a ABNT certificou o sistema.

Também é necessário preservar resultados históricos quando uma errata, edição corrigida, emenda ou nova edição alterar o perfil aplicável. Reescrever o perfil usado em uma execução destruiria a explicação do resultado e permitiria uma migração silenciosa de claims.

## Decisão

Adotamos cinco promessas canônicas, em ordem crescente de força:

1. **normative_derivation / conteúdo derivado**: regra ou evidência calculada a partir do perfil identificado;
2. **candidate_framing / enquadramento candidato**: classificação automática ainda sujeita à revisão;
3. **professional_validation / validação profissional**: veredicto independente e delimitado de profissional habilitado;
4. **institutional_approval / aprovação institucional**: aceitação organizacional do pacote de evidências e do release;
5. **conformity_claim / claim de conformidade**: autorização explícita para uma declaração pública limitada ao escopo aprovado.

Cada promessa possui estado `pending`, `satisfied`, `rejected` ou `withdrawn`, evidências tipadas e data. Uma evidência carrega sua referência imutável, o hash SHA-256 do conteúdo e a identidade completa do perfil que a produziu. Uma promessa posterior só pode ser satisfeita quando as anteriores necessárias estiverem satisfeitas. Aprovação institucional não converte automaticamente um enquadramento em conformidade.

Toda assurance declara um escopo fechado: versões do produto e do motor, método, tipologia, cenário, contratos de entrada e saída, ambiente, política de tolerância e pacote de evidências. O registro também é marcado como `current` ou `historical`; perfis superados ou retirados só podem gerar registro histórico.

Perfis possuem ciclo de vida `active`, `superseded` ou `withdrawn`. Erratas e correções são eventos de linhagem; não alteram o perfil anterior. Um perfil superado ou retirado continua válido para reprodução histórica, mas não autoriza claim vigente. Perfis personalizados usam identidade `custom`, são explicitamente não normativos e não podem satisfazer `conformity_claim`.

## Consequências

- A interface e os documentos devem usar a linguagem correspondente ao nível mais alto efetivamente satisfeito.
- Resultados automáticos podem ser úteis antes da validação, mas não podem ser apresentados como laudo conforme.
- A evidência de uma aprovação precisa apontar para a identidade completa do perfil e para sua linhagem.
- Uma nova edição ou errata exige nova identidade, análise de impacto e nova validação no escopo afetado.
- A linhagem de supersessão deve apontar para um sucessor existente, ativo e reciprocamente relacionado; uma referência órfã bloqueia o carregamento do manifesto.
- O modelo é deliberadamente conservador: falta de evidência resulta em bloqueio ou linguagem histórica, não em inferência otimista. Um registro histórico nunca é exposto como claim vigente.
