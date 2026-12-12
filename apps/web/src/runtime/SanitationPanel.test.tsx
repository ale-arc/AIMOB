import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { describe, expect, it, vi } from '#test';
import {
  regressionMethodResultSchema,
  SANITATION_CONTRACT,
  type RegressionMethodResult,
} from '@aimob/contracts';
import { SanitationPanel } from './SanitationPanel';
import type { ElementDecision } from './sanitation';

const HASH = 'b'.repeat(64);
const EXECUTION = '5d0c9c51-3a0f-4bb2-9a3e-4c1f8e6f9a20';
const ids = ['A-10', 'A-20', 'A-30', 'A-40', 'A-50'];
const studentized = [0.4, -2.6, 0.9, 2.3, -0.2];

/** O que a família publica além do limiar; `null` é a execução anterior ao contrato. */
type Comparison = { operator: '>=' | '>' | '<'; absolute: boolean };
interface Options {
  residualVariance?: boolean;
  unitLeverage?: boolean;
  comparison?: Comparison | null;
  statistics?: number[];
}

const UNIT_LEVERAGE = 'Alavancagem unitária: resíduo indefinido.';
const NO_VARIANCE = 'Variância residual nula ou abaixo da resolução numérica.';
const COLLINEAR = 'R² auxiliar unitário: VIF não representável.';

function result(options: Options = {}): RegressionMethodResult {
  const studentizedValues = options.statistics ?? studentized;
  const comparison =
    options.comparison === undefined ? ({ operator: '>=', absolute: true } as const) : options.comparison;
  const examined = options.residualVariance ?? true;
  const isolated = (index: number) => options.unitLeverage === true && index === 2;
  const observations = ids.map((element_id, index) => ({
    position: index + 1,
    element_id,
    observed_original: 100 + index * 10,
    fitted_original: 101 + index * 10,
    residual_original: -1,
    relative_residual: -1 / (100 + index * 10),
    transformed_fitted: 101 + index * 10,
    transformed_residual: -1,
    leverage: isolated(index) ? 1 : 0.2,
    studentized_internal: examined && !isolated(index) ? studentizedValues[index]! : null,
    studentized_external: examined && !isolated(index) ? studentizedValues[index]! : null,
    cooks_distance: examined && !isolated(index) ? 0.1 * index : null,
    dffits: examined && !isolated(index) ? 0.1 : null,
    ...(isolated(index) ? { influence_unavailable_reason: UNIT_LEVERAGE } : {}),
    variation: {
      initial: 10,
      initial_percent: 20,
      residual: 1,
      residual_percent: 20,
      explained: 9,
      explained_percent: 20,
    },
  }));
  const point = (index: number) => ({ position: index + 1, element_id: ids[index]! });
  const family = examined
    ? {
        status: 'examined',
        suggestions: [1, 3].map(index => ({
          ...point(index),
          statistic: studentizedValues[index]!,
          threshold: 2,
          automatic_exclusion: false,
        })),
        ...(options.unitLeverage
          ? { not_examined: [{ ...point(2), reason: UNIT_LEVERAGE }] }
          : {}),
      }
    : {
        status: 'not_examinable',
        reason: 'Variância residual nula.',
        not_examined: ids.map((_, index) => ({ ...point(index), reason: 'Variância residual nula.' })),
      };
  const wire = {
    engine_version: '2.7.0',
    policy: {},
    input_hash: 'h',
    observation_count: 5,
    degrees_of_freedom: 3,
    coefficients: { intercept: 1, area: 2 },
    standard_errors: { intercept: 0.1, area: 0.1 },
    p_values: { intercept: 0.01, area: 0.01 },
    r_squared: 0.9,
    multiple_correlation_coefficient: 0.95,
    adjusted_r_squared: 0.88,
    f_statistic: 30,
    model_p_value: 0.001,
    fitted_values: observations.map(row => row.fitted_original),
    residuals: observations.map(row => row.residual_original),
    diagnostics: {
      ...(examined
        ? {}
        : {
            numeric_availability: {
              execution_status: 'completed',
              unavailable_reason: NO_VARIANCE,
              fields: ['studentized_residuals'],
            },
          }),
      influence: {
        status: 'warning',
        details: { threshold: 0.8, occurrences: examined ? [{ ...point(4), statistic: 0.95 }] : [] },
      },
      multicollinearity: {
        status: 'met',
        details: {
          vif_threshold: 10,
          vif: {
            area: options.unitLeverage
              ? { value: null, execution_status: 'skipped', unavailable_reason: COLLINEAR }
              : { value: 1.25 },
          },
        },
      },
    },
    dependent_transformation: 'identity',
    retransformation_method: 'inverse_function',
    transformed_fitted_values: observations.map(row => row.fitted_original),
    transformed_residuals: observations.map(row => row.residual_original),
    transformations: { area: 'identity' },
    descriptive_statistics: {},
    correlation_matrix: {},
    anova: {},
    coefficient_statistics: {},
    observations,
    sanitation_suggestions: {
      ...(comparison ? { contract: SANITATION_CONTRACT } : {}),
      sample_hash: HASH,
      families: [
        {
          criterion: 'studentized_residual',
          label: 'Resíduo studentizado',
          threshold: 2,
          ...comparison,
          ...family,
        },
      ],
    },
    diagnostic_plots: {
      residual_vs_fitted: ids.map((_, index) => ({
        ...point(index),
        fitted: 101 + index * 10,
        residual: -1,
        studentized_internal: examined ? studentizedValues[index]! : null,
      })),
      studentized_band: { low: -2, high: 2 },
      normal_qq: examined
        ? ids.map((_, index) => ({
            ...point(index),
            theoretical_quantile: index - 2,
            sample_quantile: studentizedValues[index]!,
          }))
        : [],
      normal_qq_unavailable_reason: examined ? null : 'Variância residual nula.',
      adherence: observations.map(row => ({
        position: row.position,
        element_id: row.element_id,
        observed: row.observed_original,
        estimated: row.fitted_original,
      })),
      adherence_axes: { abscissa: 'observed', ordinate: 'estimated' },
      ordered_residuals: ids.map((_, index) => ({
        ...point(index),
        order: index + 1,
        fitted: 101 + index * 10,
        residual: -1,
      })),
    },
    fit_statistics: {},
    elasticities: { area: 0.5 },
    sample_ranges: { area: { minimum: 60, maximum: 80 } },
  };
  return Schema.decodeUnknownSync(regressionMethodResultSchema)(wire);
}

function panel(
  options: Options & { currentSampleHash?: string } = {},
  onExclude = vi.fn(async (_: ElementDecision[]) => {}),
) {
  render(
    <SanitationPanel
      result={result(options)}
      executionId={EXECUTION}
      currentSampleHash={'currentSampleHash' in options ? options.currentSampleHash : HASH}
      editable
      onExclude={onExclude}
    />,
  );
  return onExclude;
}

const INFLUENCE_COLUMNS = ['Studentizado', 'Studentizado externo', 'Cook', 'DFFITS', 'Influência'];

/** Texto das células de um elemento nas colunas pedidas da tabela de exame. */
function cells(elementId: string, columns: string[]) {
  const table = screen.getByRole('table', { name: 'Exame por elemento' });
  const headers = within(table).getAllByRole('columnheader').map(header => header.textContent);
  const row = within(table).getByRole('row', { name: new RegExp(elementId) });
  return columns.map(column => row.children[headers.indexOf(column)]?.textContent);
}

describe('SanitationPanel', () => {
  it('identifica cada linha pelo elemento e mostra sugestão, influência, variação e coerência', () => {
    panel();
    const table = screen.getByRole('table', { name: 'Exame por elemento' });
    const row = within(table).getByRole('row', { name: /A-20/ });
    expect(within(row).getByRole('rowheader', { name: 'A-20' })).toBeTruthy();
    expect(within(row).getByText(/Sugerido: -2,6/)).toBeTruthy();
    expect(within(table).getByRole('row', { name: /A-50/ }).textContent).toContain('Cook acima de 0,8');
    expect(row.textContent).toContain('20 %');
    const coherence = screen.getByRole('columnheader', { name: 'VIF' }).closest('table')!;
    expect(within(coherence).getByRole('rowheader', { name: 'area' }).closest('tr')!.textContent).toContain('1,25');
    expect(screen.queryByText(/posição/i)).toBeNull();
  });

  it('mostra o ponto no limite como sugerido, com o operador que o motor publicou', () => {
    panel({ statistics: [0.4, -2, 0.9, 2, -0.2] });
    expect(cells('A-20', ['Resíduo studentizado'])).toEqual(['Sugerido: -2 (|r| ≥ 2)']);
    expect(cells('A-40', ['Resíduo studentizado'])).toEqual(['Sugerido: 2 (|r| ≥ 2)']);
    expect(cells('A-10', ['Resíduo studentizado'])).toEqual(['Examinado, sem sugestão']);
  });

  it('segue o operador da política do caso', () => {
    panel({ comparison: { operator: '>', absolute: false } });
    expect(cells('A-40', ['Resíduo studentizado'])).toEqual(['Sugerido: 2,3 (r > 2)']);
  });

  it('mostra só o limiar na execução anterior à publicação do operador', () => {
    panel({ comparison: null });
    expect(cells('A-20', ['Resíduo studentizado'])).toEqual(['Sugerido: -2,6 (limiar 2)']);
  });

  it('mostra valor não examinável com o motivo quando não há variância residual', () => {
    panel({ residualVariance: false });
    expect(screen.getAllByText('Valor não examinável: Variância residual nula.')).toHaveLength(5);
    expect(screen.getByText(/Q-Q indisponível/)).toBeTruthy();
  });

  it('mostra o elemento e o VIF indisponíveis com motivo, sem número saturado', () => {
    panel({ unitLeverage: true });
    const table = screen.getByRole('table', { name: 'Exame por elemento' });
    const row = within(table).getByRole('row', { name: /A-30/ });
    expect(within(row).getByText(`Valor não examinável: ${UNIT_LEVERAGE}`)).toBeTruthy();
    expect(within(table).getByRole('row', { name: /A-20/ }).textContent).toContain('Sugerido: -2,6');
    const coherence = screen.getByRole('columnheader', { name: 'VIF' }).closest('table')!;
    expect(within(coherence).getByRole('row', { name: /area/ }).textContent).toContain(
      `Indisponível: ${COLLINEAR}`,
    );
  });

  it('mostra em cada medida de influência ausente o motivo publicado para o elemento', () => {
    panel({ unitLeverage: true });
    expect(cells('A-30', INFLUENCE_COLUMNS)).toEqual(
      INFLUENCE_COLUMNS.map(() => `Indisponível: ${UNIT_LEVERAGE}`),
    );
    expect(cells('A-20', ['Cook', 'Influência'])).toEqual(['0,1', 'Abaixo do limiar']);
  });

  it('sem variância residual, mostra nas medidas o motivo publicado para a amostra', () => {
    panel({ residualVariance: false });
    expect(cells('A-10', INFLUENCE_COLUMNS)).toEqual(
      INFLUENCE_COLUMNS.map(() => `Indisponível: ${NO_VARIANCE}`),
    );
  });

  it('rotula os pontos pelo ID e o clique no ponto seleciona a linha da tabela', () => {
    const { container } = render(
      <SanitationPanel
        result={result()}
        executionId={EXECUTION}
        currentSampleHash={HASH}
        editable
        onExclude={async () => {}}
      />,
    );
    const adherence = screen.getByRole('figure', { name: 'Aderência: observado × estimado' });
    expect(within(adherence).getAllByText('A-30').length).toBeGreaterThan(0);
    const symbols = adherence.querySelectorAll('.recharts-scatter-symbol');
    expect(symbols.length).toBe(5);
    fireEvent.click(symbols[2]!);
    const selected = container.querySelector('tr[aria-selected="true"]');
    expect(selected?.id).toBe('sanitation-row-A-30');
  });

  it('exclui em lote com uma decisão por elemento, justificativa editável e confirmação individual', async () => {
    const onExclude = panel();
    fireEvent.click(screen.getByRole('button', { name: 'Selecionar sugeridos' }));
    fireEvent.click(screen.getByRole('button', { name: 'Excluir selecionados (2)' }));
    const dialog = screen.getByRole('dialog');
    const first = within(dialog).getByLabelText('Justificativa de A-20') as HTMLTextAreaElement;
    expect(first.value).toContain('-2,6');
    expect(first.value).toContain('limiar 2');
    expect(first.value).toContain(EXECUTION);

    fireEvent.change(first, { target: { value: 'curta' } });
    expect(within(dialog).getByRole('alert').textContent).toContain('ao menos 10');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir 2 elementos' }));
    expect(onExclude).not.toHaveBeenCalled();

    fireEvent.change(first, { target: { value: 'Origem conferida: dado de oferta duplicado.' } });
    fireEvent.click(within(dialog).getByLabelText('Confirmo a exclusão de A-20'));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir 2 elementos' }));
    expect(onExclude).not.toHaveBeenCalled();
    expect(within(dialog).getByText(/Confirme individualmente/)).toBeTruthy();

    fireEvent.click(within(dialog).getByLabelText('Confirmo a exclusão de A-40'));
    await act(async () => {
      fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir 2 elementos' }));
    });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(onExclude).toHaveBeenCalledTimes(1);
    const decisions = onExclude.mock.calls[0]![0];
    expect(decisions.map(decision => decision.elementId)).toEqual(['A-20', 'A-40']);
    expect(decisions[0]!.justification).toBe('Origem conferida: dado de oferta duplicado.');
    expect(decisions[1]!.origin).toEqual({
      executionId: EXECUTION,
      sampleHash: HASH,
      criterion: 'studentized_residual',
      statistic: 2.3,
      threshold: 2,
    });
  });

  it('recusa aplicar sugestão de execução cuja amostra mudou', () => {
    panel({ currentSampleHash: 'c'.repeat(64) });
    expect(screen.getByRole('status').textContent).toContain('Sugestões obsoletas');
    expect(screen.getByRole('button', { name: 'Selecionar sugeridos' })).toHaveProperty('disabled', true);
    expect(screen.getByLabelText('Selecionar A-20')).toHaveProperty('disabled', true);
  });
});
