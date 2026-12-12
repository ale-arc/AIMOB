import { useState } from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Schema } from 'effect';
import { expect, it } from '#test';
import {
  modelSearchMethodResultSchema,
  withCoherentSearchSelection,
  type RuntimeAppraisal,
} from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { ModelSearchPanel } from './ModelSearchPanel';
import { panelRegistryProbe } from '../test/panel-registry';
import { Workbench } from './Workbench';

const historical = (patch: Record<string, unknown> = {}) =>
  Schema.decodeUnknownSync(modelSearchMethodResultSchema)({
    engine_version: '2.7.0',
    profile: {},
    dependent_transform: 'identity',
    dependent_transforms: ['identity'],
    ranking_metric: 'aicc',
    budget: 100,
    total_candidates: 4,
    evaluated_candidates: 4,
    accepted_candidates: 4,
    skipped_invalid_domain: 0,
    skipped_singular: 0,
    rejected_by_sign: 0,
    truncated: false,
    candidates: [
      {
        rank: 1,
        dependent_transform: 'identity',
        variables: [{ key: 'x', transform: 'identity' }],
        aicc: 10,
        aicc_original_scale: 10,
        delta_aicc: 0,
        akaike_weight: 1,
        evidence_classification: 'supported',
        adjusted_r_squared: 0.8,
        f_statistic: 12,
        maximum_regressor_p_value: 0.02,
        model_p_value: 0.01,
        global_significance_at_5_percent: true,
        regressors_significant_at_10_percent: true,
        coefficients: { x: 2 },
        candidate_hash: 'historical-candidate',
      },
    ],
    ...patch,
  });

it('exposes partial 100/124, frozen configuration and a registrable professional reason', () => {
  let selectedReason = '';
  const result = historical({
    total_candidates: 124,
    evaluated_candidates: 100,
    truncated: true,
    budget: 100,
    search_configuration: {
      dependent_variable: 'valor_total',
      candidate_variables: ['area', 'topografia', 'localizacao'],
      transforms_by_variable: {
        area: ['identity', 'sqrt'],
        topografia: ['inverse'],
        localizacao: ['identity'],
      },
      maximum_variables: 3,
      result_limit: 10,
      observation_count: 28,
      expected_signs: {},
      scale_budgets: [{ transform: 'identity', budget: 100 }],
    },
  });
  render(
    <ModelSearchPanel
      result={result}
      revision={7}
      executionId="frozen-search"
      editable
      onSelect={(_candidate, reason) => {
        selectedReason = reason;
      }}
    />,
  );
  expect(screen.getByRole('alert')).toHaveTextContent('100 de 124');
  expect(screen.getByText(/não significa aprovação normativa/)).toBeInTheDocument();
  expect(screen.getAllByRole('button', { name: 'Selecionar candidato' })[0]).toBeDisabled();
  fireEvent.change(screen.getByLabelText('Justificativa da escolha na busca parcial'), {
    target: { value: 'Escolha limitada às combinações efetivamente examinadas.' },
  });
  fireEvent.click(screen.getAllByRole('button', { name: 'Selecionar candidato' })[0]!);
  expect(selectedReason).toBe('Escolha limitada às combinações efetivamente examinadas.');
  expect(screen.getByText('valor_total')).toBeInTheDocument();
  expect(screen.getByText('area, topografia, localizacao')).toBeInTheDocument();
});

it('shows complete, empty and historical searches without reconstructing missing configuration', () => {
  render(
    <ModelSearchPanel
      result={historical({
        candidates: [],
        accepted_candidates: 0,
        truncated: false,
        skipped_singular: 4,
      })}
      revision={1}
      executionId="old-search"
      editable
      onSelect={() => {}}
    />,
  );
  expect(
    screen.getByRole('heading', { name: 'Busca completa no espaço configurado' }),
  ).toBeInTheDocument();
  expect(screen.getByText(/Nenhuma combinação foi aceita/)).toBeInTheDocument();
  expect(screen.getByText(/Configuração efetiva não registrada/)).toBeInTheDocument();
  expect(screen.queryByRole('button', { name: 'Selecionar candidato' })).toBeNull();
});

it('labels and displays the original-scale criterion when it ordered the frozen candidates', () => {
  const result = historical();
  const first = result.candidates[0]!;
  render(
    <ModelSearchPanel
      result={historical({
        ranking_metric: 'aicc_original_scale',
        candidates: [{ ...first, aicc: 999, aicc_original_scale: 123.25 }],
      })}
      revision={2}
      executionId="corrected-search"
      editable={false}
      onSelect={() => {}}
    />,
  );
  expect(
    screen.getByRole('columnheader', { name: 'AICc na escala original de Y' }),
  ).toBeInTheDocument();
  expect(screen.getByText('123,25')).toBeInTheDocument();
  expect(screen.queryByText('999')).toBeNull();
  expect(screen.getByRole('button', { name: 'Selecionar candidato' })).toBeDisabled();
});

it('mostra na célula do candidato o motivo publicado para o AICc ausente na escala original', () => {
  const reason = 'Jacobiano indefinido: a amostra tem Y negativo.';
  const first = historical().candidates[0]!;
  render(
    <ModelSearchPanel
      result={historical({
        ranking_metric: 'aicc_original_scale',
        unavailable_reasons: { 'candidates.aicc_original_scale': reason },
        candidates: [{ ...first, aicc_original_scale: null }],
      })}
      revision={2}
      executionId="unavailable-search"
      editable={false}
      onSelect={() => {}}
    />,
  );
  expect(screen.getByRole('cell', { name: `Indisponível: ${reason}` })).toBeInTheDocument();
});

it('mostra a mesa completa com sinal na escala original e projeção do avaliando por candidato', () => {
  const first = historical().candidates[0]!;
  const sha256 = 'a'.repeat(64);
  const table = (patch: Record<string, unknown>) =>
    historical({
      engine_version: '2.13.0',
      table_contract: { version: '1.1.0', sha256 },
      candidates: [{ ...first, ...patch }],
    });
  expect(() => historical({ table_contract: { version: '1.0.0', sha256 } })).toThrow();
  expect(() =>
    historical({ candidates: [{ ...first, original_scale_signs: {} }] }),
  ).toThrow();
  render(
    <ModelSearchPanel
      result={table({
        delta_aicc: 1.5,
        akaike_weight: 0.25,
        evidence_classification: 'competitive',
        intercept: { coefficient: 3, sign_not_applicable_reason: 'não multiplica regressora.' },
        coefficients: { x: -2 },
        original_scale_signs: {
          x: { sign: null, contrary_to_expected: false, unavailable_reason: 'não monótona' },
        },
        projections: [
          {
            subject_property_id: 's1',
            designation: 'Lote 7',
            point_estimate: 1250.5,
            confidence_interval: { low: 1100, high: 1400 },
          },
          {
            subject_property_id: 's2',
            designation: 'Lote 8',
            point_estimate: null,
            confidence_interval: null,
            unavailable_reason: 'fora do domínio',
          },
        ],
      })}
      revision={3}
      executionId="table-search"
      editable
      onSelect={() => {}}
    />,
  );
  expect(screen.getByRole('columnheader', { name: 'ΔAICc' })).toBeInTheDocument();
  expect(screen.getByText('Competitivo (ΔAICc ≤ 2)')).toBeInTheDocument();
  expect(screen.getByText('0,25')).toBeInTheDocument();
  expect(screen.getByText('indeterminado: não monótona')).toBeInTheDocument();
  const intercept = screen.getByRole('rowheader', { name: 'Intercepto' }).closest('tr')!;
  expect(intercept).toHaveTextContent('não se aplica: não multiplica regressora.');
  expect(screen.queryByText(/não lido/)).toBeNull();
  const projections = screen.getByRole('list', { name: 'Projeção por avaliando' });
  expect(projections).toHaveTextContent('Lote 7: 1.250,5 · IC 1.100 a 1.400');
  expect(projections).toHaveTextContent('Lote 8: indisponível (fora do domínio)');
});

it('a busca sem o contrato da mesa diz por que não há sinal nem linha de intercepto', () => {
  render(
    <ModelSearchPanel result={historical()} revision={3} executionId="legacy" editable onSelect={() => {}} />,
  );
  expect(
    screen.getByText('não lido: a busca é anterior ao contrato da mesa completa'),
  ).toBeInTheDocument();
  expect(screen.queryByRole('rowheader', { name: 'Intercepto' })).toBeNull();
});

it('labels a search ordered by adjusted R² and keeps the AICc column and the selection', () => {
  render(
    <ModelSearchPanel
      result={historical({ ranking_metric: 'adjusted_r_squared' })}
      revision={3}
      executionId="r2-search"
      editable
      onSelect={() => {}}
    />,
  );
  expect(screen.getByText(/Ordenação por R² ajustado, do maior para o menor/)).toBeInTheDocument();
  expect(
    screen.getByRole('columnheader', { name: 'AICc na escala transformada de Y' }),
  ).toBeInTheDocument();
  expect(screen.getAllByRole('button', { name: 'Selecionar candidato' })[0]).toBeEnabled();
});

it('records partial-search justification even when the chosen configuration equals the confirmed draft', async () => {
  const runId = '4a77d372-31db-4129-8761-0dcb4a8419ff';
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'confirmed-document',
    updatedAt: '2026-10-03T00:00:00Z',
    document: newDocument(true),
  };
  const candidate = historical().candidates[0]!;
  const result = historical({
    total_candidates: 124,
    evaluated_candidates: 100,
    truncated: true,
    candidates: [{ ...candidate, variables: [{ key: 'area', transform: 'identity' }] }],
  });
  const run = {
    id: runId,
    appraisalId: appraisal.id,
    revision: 1,
    method: 'model-search' as const,
    status: 'completed' as const,
    result,
    inputHash: 'input-hash',
    snapshotHash: 'snapshot-hash',
    resultHash: 'result-hash',
    error: null,
    createdAt: appraisal.updatedAt,
  };

  let written: unknown;
  const client = createMemoryClient({
    appraisals: [appraisal],
    executions: { [appraisal.id]: [run] },
    overrides: {
      updateAppraisal: async (id, expectedRevision, document, justification) => {
        written = { expectedRevision, document, justification };
        return { ...appraisal, id, revision: 2, document };
      },
    },
  });

  function Harness() {
    const [current, setCurrent] = useState(appraisal);
    return <Workbench client={client} appraisal={current} onSaved={setCurrent} />;
  }

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Harness />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Resultado' }));
  await waitFor(() =>
    expect(
      screen.getByRole('option', { name: /Busca de modelos · revisão 1/ }),
    ).toBeInTheDocument(),
  );
  fireEvent.change(screen.getByLabelText('Execução'), { target: { value: runId } });
  fireEvent.change(await screen.findByLabelText('Justificativa da escolha na busca parcial'), {
    target: { value: 'Modelo atual escolhido dentro do subconjunto examinado.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Selecionar candidato' }));
  expect(screen.getByRole('button', { name: 'Confirmar alterações' })).not.toBeDisabled();
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));
  await waitFor(() => expect(written).toBeDefined());
  expect(written).toEqual({
    expectedRevision: 1,
    document: {
      ...appraisal.document,
      searchSelection: {
        executionId: runId,
        resultHash: 'result-hash',
        candidateHash: 'historical-candidate',
        criterion: { metric: 'aicc', value: 10 },
        model: { dependentTransformation: 'identity', variables: [{ key: 'area', transform: 'identity' }] },
        justification: 'Modelo atual escolhido dentro do subconjunto examinado.',
      },
    },
    justification: `Alterou: modelos. Escolha em busca parcial ${runId}: 100/124 combinações examinadas. Modelo atual escolhido dentro do subconjunto examinado.`,
  });
  await screen.findByText('AVALIAÇÃO · REVISÃO 2');
  expect(screen.getByRole('button', { name: 'Confirmar alterações' })).toBeDisabled();
});

it('o vínculo com a busca sai do rascunho quando o modelo deixa de ser o candidato', () => {
  const document = {
    ...newDocument(true),
    independentVariables: ['area'],
    transformations: { area: 'log' },
    dependentTransformation: 'identity',
  };
  const searchSelection = {
    executionId: 'busca',
    resultHash: 'a'.repeat(64),
    candidateHash: 'candidato',
    criterion: { metric: 'aicc', value: 10 },
    model: { dependentTransformation: 'identity', variables: [{ key: 'area', transform: 'log' }] },
  };
  const linked = { ...document, searchSelection };
  expect(withCoherentSearchSelection(linked)).toBe(linked);
  const edited = withCoherentSearchSelection({ ...linked, transformations: { area: 'sqrt' } });
  expect(edited).not.toHaveProperty('searchSelection');
  expect(edited.transformations).toEqual({ area: 'sqrt' });
});

it('guarda a justificativa da escolha como rascunho recuperável até a seleção', () => {
  const { Registry, drafts } = panelRegistryProbe();
  const result = historical({ total_candidates: 124, evaluated_candidates: 100, truncated: true });
  const panel = (shown: boolean) => (
    <Registry>
      {shown && (
        <ModelSearchPanel result={result} revision={7} executionId="frozen-search" editable onSelect={() => {}} />
      )}
    </Registry>
  );
  const view = render(panel(true));
  fireEvent.change(screen.getByLabelText('Justificativa da escolha na busca parcial'), {
    target: { value: 'Escolha restrita ao examinado.' },
  });
  expect(drafts()).toEqual({ 'candidate:frozen-search': 'Escolha restrita ao examinado.' });

  view.rerender(panel(false));
  view.rerender(panel(true));
  expect(screen.getByLabelText('Justificativa da escolha na busca parcial')).toHaveValue(
    'Escolha restrita ao examinado.',
  );

  fireEvent.click(screen.getAllByRole('button', { name: 'Selecionar candidato' })[0]!);
  expect(drafts()).toEqual({});
});
