import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import type {
  FramingReview,
  RegressionMethodResult,
  RuntimeAppraisal,
  RuntimeExecution,
} from '@aimob/contracts';
import { expect, it } from '#test';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';
import { RegressionResult } from './workbench/shared/RegressionResult';
import { FramingReviewHistory } from './workbench/report/FramingReviewSection';

/** #87: the remaining open fields of the workbench come out as labelled tables, never raw JSON. */

const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const valueOf = (table: HTMLElement, label: string) =>
  within(table).getByRole('rowheader', { name: label }).nextElementSibling;
const noRawJson = (container: HTMLElement) => {
  expect(container.querySelector('.runtime-json, pre')).toBeNull();
};

function renderWorkbench(appraisal: RuntimeAppraisal, options: Parameters<typeof createMemoryClient>[0] = {}) {
  const client = createMemoryClient({ appraisals: [appraisal], ...options });
  return render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
}

const appraisalWith = (document: RuntimeAppraisal['document'], revision = 1): RuntimeAppraisal => ({
  id: appraisalId,
  revision,
  documentHash: 'current-hash',
  updatedAt: '2026-12-10T00:00:00Z',
  document,
});

it('histórico monta o documento da revisão, em tabela rotulada, só enquanto ela está aberta', async () => {
  const legacy = newDocument(true);
  const revision = (number: number) => ({
    appraisalId,
    revision: number,
    document: legacy,
    documentHash: `hash-${number}`,
    justification: 'Revisão anterior.',
    createdAt: '2026-10-02T00:00:00Z',
  });
  const { container } = renderWorkbench(appraisalWith(legacy, 3), {
    history: { [appraisalId]: [revision(2), revision(1)] },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Histórico' }));
  const summary = await screen.findByText(/^Revisão 1 ·/);
  // Read from the DOM, not by role: a closed `details` hides its rows without unmounting them.
  const mountedCaptions = () =>
    [...container.querySelectorAll('details table')].map(table => table.querySelector('caption')?.textContent);
  expect(mountedCaptions()).toEqual([]);

  fireEvent.click(summary);
  const table = await screen.findByRole('table', { name: 'Documento da revisão 1' });
  expect(valueOf(table, 'title')).toHaveTextContent(legacy.title);
  expect(mountedCaptions()).toEqual(['Documento da revisão 1']);
  noRawJson(container);

  fireEvent.click(summary);
  await waitFor(() => expect(mountedCaptions()).toEqual([]));
});

it('configuração histórica de fatores sai em tabela, com o motivo do campo ausente', () => {
  const document = {
    ...newDocument(true),
    factors: { mode: 'legacy', weights: { area: 0.5 }, cap: null, unavailable_reason: 'Teto não declarado.' },
  };
  const { container } = renderWorkbench(appraisalWith(document));
  fireEvent.click(screen.getByRole('button', { name: 'Modelos' }));
  const table = screen.getByRole('table', { name: 'Configuração histórica de fatores' });
  expect(valueOf(table, 'weights.area')).toHaveTextContent('0,5');
  expect(valueOf(table, 'cap')).toHaveTextContent('Indisponível: Teto não declarado.');
  noRawJson(container);
});

it('resultado histórico de fatores sai em tabela rotulada', async () => {
  const appraisal = appraisalWith(newDocument(true));
  const execution = {
    id: '72345678-1234-4234-8234-123456789abc',
    appraisalId,
    revision: 1,
    method: 'factors',
    status: 'completed',
    inputHash: 'input-hash',
    snapshotHash: 'c'.repeat(64),
    resultHash: 'd'.repeat(64),
    error: null,
    createdAt: '2026-12-10T00:00:00Z',
    result: {
      input_hash: 'input-hash',
      elements: [],
      characterization: { kind: 'legacy', table3_item_id: '4', foundation_grade_ceiling: null, reason: 'Sem fonte.' },
      estimate: null,
      estimate_unavailable_reason: 'Resultado histórico sem estimativa.',
    },
  } as unknown as RuntimeExecution;
  const { container } = renderWorkbench(appraisal, { executions: { [appraisalId]: [execution] } });
  fireEvent.click(screen.getByRole('button', { name: 'Resultado' }));
  await screen.findByRole('option', { name: /revisão 1/ });
  fireEvent.change(screen.getByLabelText('Execução'), { target: { value: execution.id } });
  const table = await screen.findByRole('table', { name: 'Resultado histórico de fatores' });
  expect(valueOf(table, 'characterization.reason')).toHaveTextContent('Sem fonte.');
  expect(valueOf(table, 'estimate')).toHaveTextContent('Indisponível: Resultado histórico sem estimativa.');
  expect(valueOf(table, 'elements')).toHaveTextContent('Lista vazia');
  noRawJson(container);
});

it('regressão: detalhes de diagnóstico e memória estatística em tabelas com scope', () => {
  const result = {
    coefficients: { intercept: 1.5, area: 0.25 },
    standard_errors: { intercept: 0.1 },
    p_values: { intercept: 0.01 },
    adjusted_r_squared: 0.8,
    r_squared: 0.82,
    observation_count: 12,
    model_p_value: 0.001,
    projections: [],
    diagnostics: {
      normality: { status: 'met', statistic: 1.2, p_value: null, unavailable_reason: 'Amostra pequena.' },
    },
    anova: { regression: { df: 1, f: 40 } },
    descriptive_statistics: { area: { mean: 100 } },
    correlation_matrix: null,
    frequency_distributions: [],
    fit_statistics: { aic: 12.5 },
    compliance: { classification: 'candidate' },
  } as unknown as RegressionMethodResult;
  const { container } = render(
    <RegressionResult
      result={result}
      document={newDocument(true)}
      conversions={undefined}
      signChecks={undefined}
      sanitation={null}
    />,
  );
  const coefficients = screen.getByRole('table', { name: 'Coeficientes e inferência' });
  for (const header of within(coefficients).getAllByRole('columnheader'))
    expect(header).toHaveAttribute('scope', 'col');
  expect(within(coefficients).getByRole('rowheader', { name: 'area' })).toHaveAttribute('scope', 'row');
  expect(valueOf(coefficients, 'area')?.nextElementSibling).toHaveTextContent(
    'Indisponível: erro padrão não publicado pelo motor',
  );
  const normality = screen.getByRole('table', { name: 'Detalhes publicados · Normalidade' });
  expect(valueOf(normality, 'p_value')).toHaveTextContent('Indisponível: Amostra pequena.');
  expect(valueOf(screen.getByRole('table', { name: 'ANOVA' }), 'regression.f')).toHaveTextContent('40');
  expect(valueOf(screen.getByRole('table', { name: 'Ajuste' }), 'aic')).toHaveTextContent('12,5');
  expect(screen.getByText('Correlações: nenhum campo publicado.')).toBeInTheDocument();
  noRawJson(container);
});

it('regressão: p global ausente mostra o motivo publicado pelo motor, e os números saem pelo formatador único', () => {
  const reason = 'Variância residual nula ou abaixo da resolução numérica.';
  const result = {
    coefficients: { intercept: 1.5 },
    standard_errors: {},
    p_values: {},
    adjusted_r_squared: 1,
    r_squared: 1,
    observation_count: 5,
    model_p_value: null,
    projections: [{ designation: 'Lote 1', point_estimate: 0.000000001, interval_unavailable_reason: 'Sem resíduo.' }],
    diagnostics: {
      numeric_availability: { execution_status: 'completed', unavailable_reason: reason, fields: ['model_p_value'] },
    },
  } as unknown as RegressionMethodResult;
  render(
    <RegressionResult
      result={result}
      document={newDocument(true)}
      conversions={undefined}
      signChecks={undefined}
      sanitation={null}
    />,
  );
  const metric = screen.getByText('p global').nextElementSibling;
  expect(metric).toHaveTextContent(`Indisponível: ${reason}`);
  // A tiny estimate is not shown as zero: the single formatter switches to scientific notation.
  expect(screen.getByText(/^Estimativa:/)).not.toHaveTextContent(/Estimativa: 0$/);
});

it('regressão: p global ausente sem motivo publicado diz que o motor não o publicou', () => {
  const result = {
    coefficients: { intercept: 1.5 },
    standard_errors: {},
    p_values: {},
    adjusted_r_squared: 1,
    r_squared: 1,
    observation_count: 5,
    model_p_value: null,
    projections: [],
    diagnostics: {},
  } as unknown as RegressionMethodResult;
  render(
    <RegressionResult
      result={result}
      document={newDocument(true)}
      conversions={undefined}
      signChecks={undefined}
      sanitation={null}
    />,
  );
  expect(screen.getByText('p global').nextElementSibling).toHaveTextContent(
    'Indisponível: valor-p global não publicado pelo motor',
  );
});

it('histórico dos julgamentos sai em tabela por julgamento', () => {
  const review = {
    id: 'review-1',
    hash: 'seal',
    document: {
      executionId: 'execution-1',
      subjectId: 'subject-1',
      resultHash: 'r',
      snapshotHash: 's',
      profileHash: 'p',
      actorId: 'local',
      recordedAt: '2026-12-01T10:00:00Z',
      professionalName: 'Profissional',
      professionalRegistration: 'CREA',
      framing: { final_grade: null, candidate_grade: 'II', points: 10, is_final: false },
    },
  } as unknown as FramingReview;
  const { container } = render(<FramingReviewHistory reviews={[review]} />);
  const table = screen.getByRole('table', { name: 'Julgamento review-1' });
  expect(valueOf(table, 'document.professionalName')).toHaveTextContent('Profissional');
  expect(valueOf(table, 'document.framing.final_grade')).toHaveTextContent(
    'Indisponível: sem valor publicado',
  );
  noRawJson(container);
});
