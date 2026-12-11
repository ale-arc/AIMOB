# ADR 0031: termos de evolução interna do `changeKind` no manifesto de governança de perfis normativos

- Status: Accepted
- Data: 2026-08-30
- Escopo: manifesto de governança (`normative/profiles/governance-manifest.json`), contratos TypeScript (`@aimob/contracts`), modelos Python (`aimob_analytics`), JSON Schema (`governance.schema.json`), documentação de domínio (`CONTEXT.md`)

## Contexto

A governança de perfis normativos no AIMOB utiliza o manifesto `governance-manifest.json` para registrar a proveniência externa de cada identidade publicada. O campo `changeKind` admitia originalmente apenas cinco valores: `edition`, `corrected_edition`, `erratum`, `amendment` e `custom`.

A [ADR 0019 §2b](file:///c:/Users/alexa/Documents/Extras/AIMOB/docs/adr/0019-conferencia-dissolve-lacuna-em-identidade-nova.md) registrou formalmente uma divergência aberta:
- `custom` é expressamente vedado para perfis oficiais (`classification: "official"`).
- `corrected_edition`, `erratum` e `amendment` afirmam a ocorrência de eventos normativos formais emitidos pela ABNT (e exigem registro de errata incorporada na validação).
- `edition` afirma a publicação de uma nova edição pela entidade normalizadora.

Quando as identidades `NBR14653-2@2011.v2` (introdução do método de fatores com lacuna declarada), `NBR14653-2@2011.v3` (inclusão da nota da Tabela 5) e `NBR14653-2@2011.v4` (conferência do texto integral que dissolveu a lacuna de limites por fator) foram criadas, a ABNT não havia publicado nenhuma nova edição, errata ou emenda da norma de 2011. Todas essas identidades foram gravadas com `changeKind: "edition"` por pura eliminação de vocabulário.

Essa contradição documental comprometia a proveniência: o registro de linhagem afirmava a existência de eventos da norma inexistentes, enquanto o [CONTEXT.md](file:///c:/Users/alexa/Documents/Extras/AIMOB/CONTEXT.md) e a ADR 0019 reconheciam que a ampliação de cobertura e a dissolução de lacuna por conferência permitem a criação de identidades ativas paralelas.

A issue [#387](https://github.com/ale-arc/aimob-privado/issues/387) foi aberta para sanar definitivamente essa dívida de vocabulário e governança.

## Decisão

1. **Expansão do enum `changeKind` com termos de evolução interna.**
   O enum `changeKind` é expandido no contrato TypeScript (`normativeProfileChangeKinds`), no schema JSON (`governance.schema.json`) e no runtime Python (`ProfileChangeKind`) para admitir sete valores:
   - `edition`: publicação inicial ou nova edição formal da norma.
   - `corrected_edition`: edição corrigida formal publicada pela entidade normalizadora (exige errata incorporada).
   - `erratum`: errata formal emitida pela entidade normalizadora (exige errata incorporada).
   - `amendment`: emenda formal emitida pela entidade normalizadora (exige errata incorporada).
   - `coverage_expansion`: ampliação de cobertura interna do perfil normativo (adição de métodos, tabelas ou regras da mesma edição já vigente).
   - `gap_resolution`: conferência no texto integral que dissolve lacuna previamente declarada em número conferido.
   - `custom`: perfil de uso interno ou personalizado não oficial.

2. **Regime de validação para `coverage_expansion` e `gap_resolution`.**
   - **Exclusividade oficial**: os dois novos termos são exclusivos de perfis oficiais (`classification: "official"`). Perfis personalizados continuam restritos ao valor `custom`.
   - **Ausência de erratas incorporadas**: não exigem erratas incorporadas da ABNT.
   - **Convivência paralela sem supersessão compulsória**: não exigem nem impõem supersessão (`supersedes`/`supersededBy` permanecem opcionais). Identidades com `coverage_expansion` e `gap_resolution` convivem ativas paralelamente, permitindo que cada vertical de cálculo declare a identidade de que necessita.
   - **Fonte de governança obrigatória**: exigem `sourceReference` não nulo e não vazio com o registro detalhado da fonte/seções conferidas.

3. **Retificação retroativa do manifesto de governança.**
   O `governance-manifest.json` é retificado para refletir com exatidão a história das identidades publicadas:
   - `NBR14653-2@2011.v1`: permanece `edition` (publicação inicial da edição 2011).
   - `NBR14653-2@2011.v2`: retificado para `coverage_expansion` (inclusão do tratamento por fatores com lacuna declarada).
   - `NBR14653-2@2011.v3`: retificado para `coverage_expansion` (inclusão da nota da Tabela 5).
   - `NBR14653-2@2011.v4`: retificado para `gap_resolution` (dissolução da lacuna de limites por fator após conferência do texto integral do Anexo B.2.2).
   - `NBR14653-1@2019.v1`: permanece `corrected_edition` (incorpora Errata 1:2019).

4. **Preservação absoluta dos `profileHash`.**
   O `profileHash` é calculado exclusivamente a partir do conteúdo canônico do arquivo de regras do perfil normativo (`normative/profiles/NBR14653-*.json`). Como o `governance-manifest.json` é um artefato externo ao payload do perfil, a retificação do manifesto não altera nenhum byte dos arquivos de perfil e preserva 100% da integridade e reproducibilidade das execuções históricas seladas.

5. **Resolução da dívida da ADR 0019 §2b.**
   A ressalva de divergência aberta registrada na ADR 0019 §2b fica formalmente sanada por esta decisão.

## Consequências

- Os validadores TypeScript e Python passam a garantir que qualquer nova ampliação de cobertura ou resolução de lacuna utilize os termos semânticos adequados.
- A linhagem de governança passa a expressar a realidade factual do ciclo de vida dos perfis, eliminando afirmações falsas de novos atos da ABNT.
- A documentação de domínio (`CONTEXT.md` e `normative/profiles/README.md`) e os testes das suítes de contratos, API e analytics passam a operar sob o vocabulário unificado.
