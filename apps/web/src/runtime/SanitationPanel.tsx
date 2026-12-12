import { useState } from 'react';
import {
  diagnosticOccurrences,
  elementExamination,
  regressionCoherence,
  type RegressionMethodResult,
  type RegressionObservation,
  type SanitationFamily,
} from '@aimob/contracts';
import { numericUnavailableReason } from './numeric-availability';
import { formatNumeric, formatOrReason, unavailable } from './numeric-format';
import { ElementScatter } from './ElementScatter';
import { ExclusionDialog } from './ExclusionDialog';
import {
  isStale,
  studentizedGuides,
  suggestedJustification,
  type ElementDecision,
} from './sanitation';

const RANGE_UNPUBLISHED = 'faixa amostral não publicada pelo motor';
const VARIATION_UNPUBLISHED = 'variação não publicada pelo motor';

/** Uma parcela da variação do elemento: soma de quadrados e participação percentual. */
function VariationCell({
  variation,
  part,
}: {
  variation: RegressionObservation['variation'];
  part: 'initial' | 'residual' | 'explained';
}) {
  if (!variation) return <td>{unavailable(VARIATION_UNPUBLISHED)}</td>;
  return (
    <td>
      {formatNumeric(variation[part], 2)} ·{' '}
      {formatOrReason(variation[`${part}_percent`], 'participação não publicada pelo motor', 2, ' %')}
    </td>
  );
}

/** O que cada família de critério diz sobre um elemento. */
function familyVerdict(family: SanitationFamily, elementId: string) {
  if (family.status === 'not_examinable') {
    const entry = family.not_examined.find(item => item.element_id === elementId);
    return { text: `Valor não examinável: ${entry?.reason ?? family.reason}`, suggestion: null };
  }
  const skipped = family.not_examined?.find(item => item.element_id === elementId);
  if (skipped) return { text: `Valor não examinável: ${skipped.reason}`, suggestion: null };
  const suggestion = family.suggestions.find(item => item.element_id === elementId) ?? null;
  return {
    text: suggestion
      ? `Sugerido: ${formatNumeric(suggestion.statistic, 4)} além de ±${formatNumeric(family.threshold, 4)}`
      : 'Examinado, sem sugestão',
    suggestion,
  };
}

/**
 * Área de saneamento guiado: exame por elemento, gráficos rotulados pelo ID, coerência das
 * regressoras e exclusão assistida em lote. Sugerir não é excluir; a decisão é do profissional.
 */
export function SanitationPanel({
  result,
  executionId,
  currentSampleHash,
  editable,
  onExclude,
}: {
  result: RegressionMethodResult;
  executionId: string;
  currentSampleHash: string | undefined;
  editable: boolean;
  onExclude: (decisions: ElementDecision[]) => Promise<void>;
}) {
  const [focused, setFocused] = useState<string | null>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [dialog, setDialog] = useState<ElementDecision[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const examination = elementExamination(result);
  const coherence = regressionCoherence(result);

  const coherenceTable = (
    <>
      <h3>Coerência das regressoras</h3>
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Regressora</th>
              <th scope="col">Mínimo da amostra</th>
              <th scope="col">Máximo da amostra</th>
              <th scope="col">VIF</th>
            </tr>
          </thead>
          <tbody>
            {coherence.regressors.map(row => (
              <tr key={row.variable}>
                <th scope="row" className="runtime-row-header">{row.variable}</th>
                <td>{formatOrReason(row.minimum, RANGE_UNPUBLISHED, 4)}</td>
                <td>{formatOrReason(row.maximum, RANGE_UNPUBLISHED, 4)}</td>
                <td>
                  {formatOrReason(row.vif, row.vifUnavailableReason ?? 'VIF não publicado pelo motor', 2)}
                  {row.vif !== null &&
                    coherence.vifThreshold !== null &&
                    row.vif >= coherence.vifThreshold &&
                    ` · acima de ${formatNumeric(coherence.vifThreshold, 4)}`}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );

  if (!examination) {
    return (
      <section aria-labelledby="sanitation-heading">
        <h3 id="sanitation-heading">Saneamento guiado</h3>
        <p className="runtime-notice">
          Execução anterior ao exame por elemento. Reexecute a regressão para ver a tabela, os
          gráficos rotulados e as sugestões de saneamento.
        </p>
        {coherenceTable}
      </section>
    );
  }

  const { plots, sanitation } = examination;
  const stale = isStale(sanitation.sample_hash, currentSampleHash);
  const influence = diagnosticOccurrences(result, 'influence');
  const influential = new Map(
    influence?.occurrences.map(item => [item.element_id, item.statistic]) ?? [],
  );
  // Sem variância residual o motor declara o motivo uma vez, para a amostra inteira.
  const sampleReason = numericUnavailableReason(result, 'studentized_residuals');
  const influenceReason = (row: RegressionObservation) =>
    row.influence_unavailable_reason ?? sampleReason ?? 'medida de influência não publicada pelo motor';
  const select = (elementId: string) => {
    setFocused(elementId);
    globalThis.document
      ?.getElementById(`sanitation-row-${elementId}`)
      ?.scrollIntoView?.({ block: 'nearest' });
  };
  const toggle = (elementId: string, on: boolean) => {
    const next = new Set(selected);
    if (on) next.add(elementId);
    else next.delete(elementId);
    setSelected(next);
  };

  function decisionFor(row: RegressionObservation): ElementDecision {
    const suggested = sanitation.families
      .map(family => ({ family, verdict: familyVerdict(family, row.element_id) }))
      .find(item => item.verdict.suggestion);
    const cook = influential.get(row.element_id);
    const criterion = suggested
      ? {
          criterion: suggested.family.criterion,
          label: `${suggested.family.label} de`,
          statistic: suggested.verdict.suggestion!.statistic,
          threshold: suggested.family.threshold,
        }
      : cook !== undefined
        ? {
            criterion: 'cooks_distance',
            label: 'distância de Cook de',
            statistic: cook,
            threshold: influence?.threshold,
          }
        : { criterion: 'professional_examination', label: 'exame profissional por elemento' };
    return {
      elementId: row.element_id,
      justification: suggestedJustification({
        elementId: row.element_id,
        criterionLabel: criterion.label,
        statistic: criterion.statistic,
        threshold: criterion.threshold,
        executionId,
      }),
      origin: {
        executionId,
        sampleHash: sanitation.sample_hash,
        criterion: criterion.criterion,
        ...(criterion.statistic === undefined ? {} : { statistic: criterion.statistic }),
        ...(criterion.threshold === undefined ? {} : { threshold: criterion.threshold }),
      },
    };
  }

  const chosen = result.observations.filter(row => selected.has(row.element_id));
  const chartProps = { selected: focused, onSelect: select };
  return (
    <section aria-labelledby="sanitation-heading">
      <h3 id="sanitation-heading">Saneamento guiado</h3>
      {stale && (
        <p role="status" className="runtime-notice">
          Sugestões obsoletas: a amostra mudou desde esta execução. Reexecute a regressão para
          aplicar uma exclusão assistida.
        </p>
      )}
      <div className="runtime-actions">
        <button
          type="button"
          disabled={!editable || stale || chosen.length === 0}
          onClick={() => setDialog(chosen.map(decisionFor))}
        >
          Excluir selecionados ({chosen.length})
        </button>
        <button
          type="button"
          disabled={stale || !editable}
          onClick={() =>
            setSelected(
              new Set(
                sanitation.families.flatMap(family =>
                  family.status === 'examined'
                    ? family.suggestions.map(item => item.element_id)
                    : [],
                ),
              ),
            )
          }
        >
          Selecionar sugeridos
        </button>
      </div>
      <div className="runtime-table-wrap">
        <table aria-label="Exame por elemento">
          <thead>
            <tr>
              <th scope="col">Selecionar</th>
              <th scope="col">Elemento</th>
              <th scope="col">Observado</th>
              <th scope="col">Estimado</th>
              <th scope="col">Resíduo</th>
              <th scope="col">Resíduo relativo</th>
              <th scope="col">Studentizado</th>
              <th scope="col">Studentizado externo</th>
              <th scope="col">Alavancagem</th>
              <th scope="col">Cook</th>
              <th scope="col">DFFITS</th>
              <th scope="col">Variação inicial</th>
              <th scope="col">Variação residual</th>
              <th scope="col">Variação explicada</th>
              {sanitation.families.map(family => (
                <th scope="col" key={family.criterion}>{family.label}</th>
              ))}
              <th scope="col">Influência</th>
            </tr>
          </thead>
          <tbody>
            {result.observations.map(row => (
              <tr
                key={row.element_id}
                id={`sanitation-row-${row.element_id}`}
                aria-selected={focused === row.element_id}
                className={focused === row.element_id ? 'selected' : ''}
                onClick={() => setFocused(row.element_id)}
              >
                <td>
                  <input
                    type="checkbox"
                    aria-label={`Selecionar ${row.element_id}`}
                    disabled={stale || !editable}
                    checked={selected.has(row.element_id)}
                    onChange={e => toggle(row.element_id, e.target.checked)}
                  />
                </td>
                <th scope="row">{row.element_id}</th>
                <td>{formatNumeric(row.observed_original, 2)}</td>
                <td>{formatNumeric(row.fitted_original, 2)}</td>
                <td>{formatNumeric(row.residual_original, 2)}</td>
                <td>
                  {formatOrReason(
                    row.relative_residual == null ? null : row.relative_residual * 100,
                    'resíduo relativo não publicado pelo motor',
                    2,
                    ' %',
                  )}
                </td>
                <td>{formatOrReason(row.studentized_internal, influenceReason(row), 4)}</td>
                <td>{formatOrReason(row.studentized_external, influenceReason(row), 4)}</td>
                <td>{formatNumeric(row.leverage, 4)}</td>
                <td>{formatOrReason(row.cooks_distance, influenceReason(row), 4)}</td>
                <td>{formatOrReason(row.dffits, influenceReason(row), 4)}</td>
                <VariationCell variation={row.variation} part="initial" />
                <VariationCell variation={row.variation} part="residual" />
                <VariationCell variation={row.variation} part="explained" />
                {sanitation.families.map(family => (
                  <td key={family.criterion}>{familyVerdict(family, row.element_id).text}</td>
                ))}
                <td>
                  {influence && influential.has(row.element_id)
                    ? `Cook acima de ${formatNumeric(influence.threshold, 4)}`
                    : row.cooks_distance == null
                      ? unavailable(influenceReason(row))
                      : 'Abaixo do limiar'}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="runtime-element-charts">
        <ElementScatter
          title="Resíduo studentizado × ajustado"
          xLabel="Ajustado (escala da regressão)"
          yLabel="Resíduo studentizado"
          points={plots.residual_vs_fitted.map(point => ({
            element_id: point.element_id,
            x: point.fitted,
            y: point.studentized_internal ?? point.residual,
          }))}
          guides={studentizedGuides(plots.studentized_band)}
          {...chartProps}
        />
        {plots.normal_qq.length > 0 ? (
          <ElementScatter
            title="Q-Q normal dos resíduos studentizados"
            xLabel="Quantil teórico"
            yLabel="Quantil amostral"
            points={plots.normal_qq.map(point => ({
              element_id: point.element_id,
              x: point.theoretical_quantile,
              y: point.sample_quantile,
            }))}
            guides={[{ kind: 'diagonal' }]}
            {...chartProps}
          />
        ) : (
          <p className="runtime-notice">
            Q-Q indisponível: {plots.normal_qq_unavailable_reason ?? 'sem resíduos examináveis.'}
          </p>
        )}
        <ElementScatter
          title="Aderência: observado × estimado"
          xLabel="Observado"
          yLabel="Estimado"
          points={plots.adherence.map(point => ({
            element_id: point.element_id,
            x: point.observed,
            y: point.estimated,
          }))}
          guides={[{ kind: 'diagonal' }]}
          {...chartProps}
        />
        <ElementScatter
          title="Resíduos ordenados pelos ajustados"
          xLabel="Ordem pelo valor ajustado"
          yLabel="Resíduo (escala da regressão)"
          points={plots.ordered_residuals.map(point => ({
            element_id: point.element_id,
            x: point.order,
            y: point.residual,
          }))}
          guides={[{ kind: 'horizontal', y: 0 }]}
          {...chartProps}
        />
      </div>
      {coherenceTable}
      {dialog && (
        <ExclusionDialog
          mode="exclude"
          decisions={dialog}
          busy={busy}
          onCancel={() => {
            setDialog(null);
            setError('');
          }}
          error={error}
          onConfirm={async decisions => {
            setBusy(true);
            setError('');
            try {
              await onExclude(decisions);
              setDialog(null);
              setSelected(new Set());
            } catch (cause) {
              setError(cause instanceof Error ? cause.message : 'A exclusão não foi gravada.');
            } finally {
              setBusy(false);
            }
          }}
        />
      )}
    </section>
  );
}
