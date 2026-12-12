import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Schema } from 'effect';
import { expect, it } from '#test';
import {
  regressionMethodResultSchema,
  type CoherenceVerdict,
  type ResponseCurve,
  type RuntimeDocument,
} from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { elasticityReading } from './elasticity';
import { ModelBehaviorPanel } from './ModelBehaviorPanel';

const SUBJECT = '2f0f7d4e-3c1a-4f4a-9d55-0d6f1d3e9a10';
const EXECUTION = '6a0c1c2e-0b7b-4a59-8f5e-3c9e2b8b7a11';
const HASH = 'a'.repeat(64);

const result = Schema.decodeUnknownSync(regressionMethodResultSchema)({
  engine_version: '2.7.0',
  policy: {},
  input_hash: 'x',
  observation_count: 34,
  degrees_of_freedom: 29,
  coefficients: { intercept: -4187.97, area: 929.56, codigo: 54.46 },
  standard_errors: {},
  p_values: {},
  r_squared: 0.9,
  multiple_correlation_coefficient: 0.95,
  adjusted_r_squared: 0.89,
  f_statistic: 72,
  model_p_value: 0.0001,
  fitted_values: [],
  residuals: [],
  diagnostics: {},
  dependent_transformation: 'sqrt',
  retransformation_method: 'inverse_function',
  transformed_fitted_values: [],
  transformed_residuals: [],
  transformations: { area: 'log', codigo: 'square' },
  descriptive_statistics: {},
  correlation_matrix: {},
  anova: {},
  coefficient_statistics: {},
  observations: [],
  sanitation_suggestions: { criteria: 'studentized_residual', suggestions: [] },
  diagnostic_plots: { residual_vs_fitted: [], normal_qq: [] },
  fit_statistics: {},
  elasticities: { area: 1.0718, codigo: null },
  sample_ranges: {},
  model_behavior: {
    estimating_function: {
      dependent_scale: 'Valor total = (−4187,97 + 929,56·ln(Área) + 54,46·Código²)²',
      transformed_scale: '√(Valor total) = −4187,97 + 929,56·ln(Área) + 54,46·Código²',
      dependent_transformation: 'sqrt',
    },
    elasticity: {
      formula: '∂Y/∂X · X/Y',
      convention: 'Elasticidade pontual.',
      points: [
        {
          point_kind: 'subject',
          subject_property_id: SUBJECT,
          designation: 'Terreno Centro',
          values: { area: 471.79, codigo: 2 },
          estimate: 3008481.9,
          elasticities: {
            area: { value: 1.0718, unavailable_reason: null },
            codigo: { value: null, unavailable_reason: 'Derivada indefinida no ponto.' },
          },
        },
      ],
    },
  },
});

const curve: ResponseCurve = {
  variable: 'area',
  variable_label: 'Área',
  transformation: 'log',
  subject_property_id: SUBJECT,
  designation: 'Terreno Centro',
  subject_value: 471.79,
  confidence_level: 0.8,
  discrete: false,
  sample_range: { minimum: 200, maximum: 900 },
  points: [
    {
      value: 200,
      estimate: 1500000,
      confidence_interval: { low: 1400000, high: 1600000 },
      prediction_interval: null,
      interval_unavailable_reason: null,
      is_subject: false,
      extrapolation: false,
      extrapolated_variables: [],
    },
    {
      value: 471.79,
      estimate: 3008481.9,
      confidence_interval: { low: 2776802.51, high: 3249442.93 },
      prediction_interval: null,
      interval_unavailable_reason: null,
      is_subject: true,
      extrapolation: true,
      extrapolated_variables: ['codigo'],
    },
  ],
  excluded: [{ value: 0, is_subject: false, reason: 'A transformação inversa não admite zero.' }],
};

function documentWith(verdicts: CoherenceVerdict[] = []): RuntimeDocument {
  const base = newDocument(true);
  return {
    ...base,
    variables: [
      { key: 'area', label: 'Área', unit: 'm²', representation: 'quantitative' },
      { key: 'codigo', label: 'Código', unit: 'código', representation: 'allocated_code' },
    ],
    modelCoherence: verdicts,
  };
}

function renderPanel(
  document: RuntimeDocument,
  onSaveVerdicts: (verdicts: CoherenceVerdict[], reason: string) => Promise<void> = async () => {},
  calls: unknown[][] = [],
  latest: { id: string; method: string; resultHash: string | null } | undefined = {
    id: EXECUTION,
    method: 'regression',
    resultHash: HASH,
  },
) {
  const client = createMemoryClient({
    overrides: {
      responseCurve: async (...args) => {
        calls.push(args);
        return curve;
      },
    },
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <ModelBehaviorPanel
        client={client}
        execution={{ id: EXECUTION, method: 'regression', resultHash: HASH }}
        latest={latest}
        result={result}
        document={document}
        editable
        onSaveVerdicts={onSaveVerdicts}
      />
    </QueryClientProvider>,
  );
}

it('lê a elasticidade em porcentagem e mostra indisponível com motivo, nunca 0', () => {
  renderPanel(documentWith());
  expect(screen.getByText(/Valor total = \(−4187,97/)).toBeInTheDocument();
  expect(screen.getByText(/Fórmula ∂Y\/∂X · X\/Y, lida em Terreno Centro/)).toBeInTheDocument();
  expect(screen.getByText('+1 % em Área → +1,0718 % no valor')).toBeInTheDocument();
  expect(
    screen.getByText('Indisponível: Derivada indefinida no ponto.'),
  ).toBeInTheDocument();
  expect(screen.getByRole('rowheader', { name: 'Área' }).closest('tr')).toHaveTextContent('1,0718');
  expect(elasticityReading('Distância', -0.25)).toBe('+1 % em Distância → −0,25 % no valor');
});

it('calcula a curva da variável escolhida e destaca o avaliando', async () => {
  const calls: unknown[][] = [];
  renderPanel(documentWith(), async () => {}, calls);
  fireEvent.change(screen.getByLabelText('Variável da curva'), { target: { value: 'area' } });
  await waitFor(() => expect(screen.getByText(/fora da curva/)).toBeInTheDocument());
  expect(calls).toEqual([[EXECUTION, SUBJECT, 'area']]);
  const subjectRow = screen.getByText(/^Avaliando · Extrapolação \(codigo\)$/).closest('tr')!;
  expect(subjectRow.className).toBe('runtime-highlight');
  expect(within(subjectRow).getByRole('rowheader', { name: '471,79' })).toBeInTheDocument();
  expect(within(subjectRow).getByText('3.008.481,90')).toBeInTheDocument();
  expect(screen.getByText(/A transformação inversa não admite zero/)).toBeInTheDocument();
});

it('registra o veredito do avaliador ancorado na execução e marca o anterior como desatualizado', async () => {
  const saved: [CoherenceVerdict[], string][] = [];
  const old: CoherenceVerdict = {
    variable: 'area',
    verdict: 'coherent',
    justification: 'Valor cresce com a área em execução anterior.',
    executionId: '0d1e2f3a-4b5c-4d6e-8f70-8192a3b4c5d6',
    resultHash: 'b'.repeat(64),
  };
  renderPanel(documentWith([old]), async (verdicts, reason) => {
    saved.push([verdicts, reason]);
  });
  expect(screen.getByText(/Desatualizado: registrado sobre outra execução/)).toBeInTheDocument();
  const button = screen.getByRole('button', { name: 'Registrar veredito de Código' });
  expect(button).toBeDisabled();
  fireEvent.change(screen.getByLabelText('Veredito de Código'), {
    target: { value: 'not_coherent' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa de Código'), {
    target: { value: 'Localização melhor deveria valorizar mais o terreno.' },
  });
  fireEvent.click(button);
  await waitFor(() => expect(saved).toHaveLength(1));
  const [verdicts, reason] = saved[0]!;
  expect(verdicts).toEqual([
    old,
    {
      variable: 'codigo',
      verdict: 'not_coherent',
      justification: 'Localização melhor deveria valorizar mais o terreno.',
      executionId: EXECUTION,
      resultHash: HASH,
    },
  ]);
  expect(reason).toBe('Veredito de coerência de Código: Não coerente com o mercado.');
});

it('não registra veredito sobre execução que não é a regressão mais recente', () => {
  renderPanel(documentWith(), async () => {}, [], {
    id: '0d1e2f3a-4b5c-4d6e-8f70-8192a3b4c5d6',
    method: 'regression',
    resultHash: 'c'.repeat(64),
  });
  fireEvent.change(screen.getByLabelText('Justificativa de Área'), {
    target: { value: 'Valor cresce com a área no mercado local.' },
  });
  expect(screen.getByRole('button', { name: 'Registrar veredito de Área' })).toBeDisabled();
  expect(screen.getAllByText(/regressão concluída mais recente/)).toHaveLength(2);
});
