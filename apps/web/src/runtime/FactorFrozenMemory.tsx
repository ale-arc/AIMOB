import type { ReactNode } from 'react';
import type { FactorHomogenizationResult } from '@aimob/contracts';
import {
  attributesText,
  MISSING_IN_SAMPLE,
  natureLabel,
  QUALIFICATION_NOT_ESTABLISHED,
  referenceLabel,
} from './factor-labels';
import { formatNumeric } from './numeric-format';

/**
 * Identity and frozen preparation of a factors result, as labelled tables. Shared by the
 * homogenization (F2) and the Chauvenet preview (F3), which replaced their raw JSON memory.
 */

type Preparation = FactorHomogenizationResult['preparation'];
export type IdentityRow = readonly [label: string, value: ReactNode];

/** Label / value pairs read row by row (`th scope="row"`). */
export function IdentityTable({ caption, rows }: { caption: string; rows: readonly IdentityRow[] }) {
  return (
    <div className="runtime-table-wrap">
      <table>
        <caption>{caption}</caption>
        <tbody>
          {rows.map(([label, value]) => (
            <tr key={label}>
              <th scope="row">{label}</th>
              <td>{value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const scopeLabel = { organization: 'Biblioteca da organização', case: 'Fonte do caso' } as const;
const applicationLabel = { documented: 'Documentada', pending: 'Pendente' } as const;

/**
 * The frozen preparation of a factors result: reference, price basis, every sample element with
 * its assignment, and the frozen source versions. The source document body and its evidence
 * snapshots stay with the versioned source (identified here by id, version and hash).
 */
export function FactorPreparationMemory({
  preparation,
  units,
}: {
  preparation: Preparation;
  units: Record<string, string>;
}) {
  const { reference, priceBasis, contextKeys } = preparation;
  const { category } = priceBasis;
  return (
    <>
      <IdentityTable
        caption="Preparação congelada"
        rows={[
          ['Avaliando', preparation.subjectId],
          ['Data de referência', preparation.referenceDate],
          ['Amostra canônica', preparation.canonicalSampleHash],
          [
            'Referência',
            `${referenceLabel[reference.kind]} · ${reference.designation} · ${reference.id}`,
          ],
          ['Justificativa da referência', reference.justification || 'Sem justificativa registrada'],
          ['Atributos da referência', attributesText(reference, units)],
          ['Contexto', `Tipologia: ${contextKeys.typologyKey} · Região: ${contextKeys.regionKey}`],
          [
            'Variável dependente',
            `${priceBasis.dependentKey} · ${priceBasis.label} · ${priceBasis.unit}`,
          ],
          [
            'Base de preço',
            `${priceBasis.baseLabel} · ${formatNumeric(priceBasis.referenceBase)} · ${priceBasis.source}`,
          ],
          [
            'Categoria do preço',
            `${category.kind === 'unit' ? 'Unitário' : 'Total'} · base ${category.baseKey} · moeda ${category.currencyUnit} · unidade da base ${category.baseUnit}`,
          ],
        ]}
      />
      <div className="runtime-table-wrap">
        <table>
          <caption>Elementos congelados na preparação</caption>
          <thead>
            <tr>
              <th scope="col">Elemento</th>
              <th scope="col">Situação</th>
              <th scope="col">Preço observado</th>
              <th scope="col">Natureza</th>
              <th scope="col">Coleta</th>
              <th scope="col">Fonte</th>
              <th scope="col">Valor da base</th>
              <th scope="col">Atributos</th>
              <th scope="col">Oferta atribuída</th>
              <th scope="col">Fatores atribuídos</th>
              <th scope="col">Justificativa</th>
            </tr>
          </thead>
          <tbody>
            {preparation.elements.map(element => (
              <tr key={element.id}>
                <th scope="row">{element.id}</th>
                <td>{element.excluded ? 'Excluído' : 'Ativo'}</td>
                <td>
                  {element.observedValue === null ? MISSING_IN_SAMPLE : formatNumeric(element.observedValue)}
                </td>
                <td>
                  {element.dataNature === null
                    ? MISSING_IN_SAMPLE
                    : (natureLabel[element.dataNature] ?? element.dataNature)}
                </td>
                <td>{element.collectedAt ?? MISSING_IN_SAMPLE}</td>
                <td>{element.source}</td>
                <td>{element.baseValue === null ? MISSING_IN_SAMPLE : formatNumeric(element.baseValue)}</td>
                <td>{attributesText(element, units)}</td>
                {element.assignment ? (
                  <>
                    <td>
                      {formatNumeric(element.assignment.offer.value)} ·{' '}
                      {element.assignment.offer.justification || 'Sem justificativa registrada'}
                    </td>
                    <td>
                      {element.assignment.factors
                        .map(
                          factor =>
                            `${factor.characteristicKey} ${formatNumeric(factor.value)} · fonte ${factor.sourceRef.sourceId} v${factor.sourceRef.version} · ${factor.sourceRef.hash}`,
                        )
                        .join('; ') || 'Nenhum fator atribuído'}
                    </td>
                  </>
                ) : (
                  <td colSpan={2}>Sem atribuição registrada na preparação</td>
                )}
                <td>{element.justification || 'Sem justificativa registrada'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="runtime-table-wrap">
        <table>
          <caption>Versões de fonte congeladas</caption>
          <thead>
            <tr>
              <th scope="col">Fonte</th>
              <th scope="col">Versão</th>
              <th scope="col">Título</th>
              <th scope="col">Escopo</th>
              <th scope="col">Aplicação</th>
              <th scope="col">Qualificação científica</th>
              <th scope="col">Registro</th>
              <th scope="col">Hash</th>
            </tr>
          </thead>
          <tbody>
            {preparation.sourceVersions.map(version => (
              <tr key={`${version.sourceId}:${version.version}`}>
                <th scope="row">{version.sourceId}</th>
                <td>{version.version}</td>
                <td>{version.document.title}</td>
                <td>
                  {scopeLabel[version.scope]}
                  {version.appraisalId && ` · avaliação ${version.appraisalId}`}
                </td>
                <td>
                  {applicationLabel[version.application.state]}
                  {version.application.reasons.map(reason => (
                    <p key={reason}>{reason}</p>
                  ))}
                </td>
                <td>
                  {QUALIFICATION_NOT_ESTABLISHED}
                  {version.scientificQualification.reasons.map(reason => (
                    <p key={reason}>{reason}</p>
                  ))}
                </td>
                <td>
                  {version.actorId} · {version.recordedAt}
                </td>
                <td>{version.hash}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
