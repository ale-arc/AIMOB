import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { Schema } from 'effect';
import { expect, it } from '#test';
import { regressionMethodResultSchema, type RuntimeDocument, type SupportNote } from '@aimob/contracts';
import fixture from '../../../../test/fixtures/multivariate-support.json';
import { newDocument } from './document';
import { SupportPanel } from './SupportPanel';

const EXECUTION = '6a0c1c2e-0b7b-4a59-8f5e-3c9e2b8b7a11';
const HASH = 'a'.repeat(64);
const [missing, observed, triangle, programmed] = fixture.supports;
const SUBJECTS = ['2f0f7d4e-3c1a-4f4a-9d55-0d6f1d3e9a10', '2f0f7d4e-3c1a-4f4a-9d55-0d6f1d3e9a11'];

function result(supports: unknown[]) {
  return Schema.decodeUnknownSync(regressionMethodResultSchema)({
    engine_version: '2.7.0', policy: {}, input_hash: 'x', observation_count: 15, degrees_of_freedom: 10,
    coefficients: { intercept: 1 }, standard_errors: {}, p_values: {}, r_squared: 0.9,
    multiple_correlation_coefficient: 0.95, adjusted_r_squared: 0.89, f_statistic: 72, model_p_value: 0.0001,
    fitted_values: [], residuals: [], diagnostics: {}, dependent_transformation: 'identity',
    retransformation_method: 'inverse_function', transformed_fitted_values: [], transformed_residuals: [],
    transformations: {}, descriptive_statistics: {}, correlation_matrix: {}, anova: {}, coefficient_statistics: {},
    observations: [], sanitation_suggestions: { criteria: 'studentized_residual', suggestions: [] },
    diagnostic_plots: { residual_vs_fitted: [], normal_qq: [] }, fit_statistics: {}, elasticities: {}, sample_ranges: {},
    projections: supports.map((support, index) => ({
      subject_property_id: SUBJECTS[index], designation: `Avaliando ${index + 1}`, point_estimate: 100,
      confidence_interval: { low: 90, high: 110 }, ...(support == null ? {} : { support }),
    })),
  });
}

function documentWith(notes: SupportNote[] = []): RuntimeDocument {
  return {
    ...newDocument(true),
    variables: [
      { key: 'x', label: 'Área', unit: 'm²', representation: 'quantitative' },
      { key: 'z', label: 'Testada', unit: 'm', representation: 'quantitative' },
      { key: 'd', label: 'Vaga', unit: '', representation: 'dichotomous' },
      { key: 'c', label: 'Padrão', unit: '', representation: 'allocated_code' },
    ],
    supportNotes: notes,
  };
}

const execution = { id: EXECUTION, resultHash: HASH };

it('distingue combinação não observada, estrato vazio e blocos calculados', () => {
  render(
    <SupportPanel execution={execution} result={result([missing, observed])} document={documentWith()} editable={false}
      onSaveNotes={async () => {}} />,
  );
  expect(screen.getByText(/Combinação do avaliando/)).toHaveTextContent('Não observada');
  expect(screen.getAllByText(/Indisponível: Estrato vazio/)).toHaveLength(3);
  expect(screen.getByText(/h₀ =/)).toBeInTheDocument();
  expect(screen.getByText(/referência prática de alavancagem/)).toBeInTheDocument();
  expect(document.body.textContent?.toLowerCase()).not.toContain('risco alto');

  fireEvent.change(screen.getByLabelText('Avaliando'), { target: { value: SUBJECTS[1] } });
  expect(screen.getByText(/Combinação do avaliando/)).toHaveTextContent('Observada');
  const neighbors = screen.getByRole('table', { name: 'Vizinhos do avaliando' });
  const links = Array.from(neighbors.querySelectorAll('a')).map(a => a.getAttribute('href'));
  expect(links.every(href => href?.startsWith('#sanitation-row-e1'))).toBe(true);
  expect(screen.getByText(/subconjunto numérico admitido/)).toBeInTheDocument();
});

it('mostra o ponto fora do envoltório dentro das faixas individuais', () => {
  render(
    <SupportPanel execution={execution} result={result([triangle])} document={documentWith()} editable={false}
      onSaveNotes={async () => {}} />,
  );
  expect(screen.getByText('Exterior')).toBeInTheDocument();
  const ranges = screen.getByRole('table', { name: 'Faixas do avaliando' });
  expect(ranges.textContent).not.toContain('Não');
  expect(within(ranges).getAllByRole('rowheader').map(cell => cell.textContent)).toEqual(['a', 'b']);
  expect(screen.getByRole('figure', { name: 'Envoltório conjunto padronizado' })).toBeInTheDocument();
  // Margem em dígitos significativos, com a tolerância que decidiu a fronteira.
  expect(screen.getByText(/margem conjunta/)).toHaveTextContent('-1,01114');
  expect(screen.getByText(/margem conjunta/)).toHaveTextContent('tolerância de fronteira');
  const scales = screen.getByRole('table', { name: 'Padronização do estrato' });
  expect(within(scales).getAllByRole('rowheader')).toHaveLength(2);
  const neighbors = screen.getByRole('table', { name: 'Vizinhos do avaliando' });
  expect(neighbors.textContent).toContain('(transformada)');
  expect(within(neighbors).getAllByRole('rowheader')).toHaveLength(neighbors.querySelectorAll('tbody tr').length);
});

it('mostra a pertença por programação linear e o motivo da margem indisponível', () => {
  const outside = { ...programmed, hull: { ...programmed!.hull, membership: 'outside' } };
  render(
    <SupportPanel execution={execution} result={result([programmed, outside])} document={documentWith()} editable={false}
      onSaveNotes={async () => {}} />,
  );
  expect(screen.getByText('Dentro (fronteira incluída)')).toBeInTheDocument();
  expect(screen.getByText(/margem conjunta/)).toHaveTextContent(
    `Indisponível: ${programmed!.hull.margin_reason}`,
  );
  expect(screen.queryByText(/Distância euclidiana em coordenadas padronizadas/)).toBeNull();
  expect(screen.queryByRole('figure', { name: 'Envoltório conjunto padronizado' })).toBeNull();

  fireEvent.change(screen.getByLabelText('Avaliando'), { target: { value: SUBJECTS[1] } });
  expect(screen.getByText('Fora')).toBeInTheDocument();
});

it('mostra o motivo publicado quando a transformação não admite o avaliando', () => {
  const reason = 'Logaritmo exige valor positivo.';
  const [first, ...others] = triangle!.ranges.variables;
  const support = {
    ...triangle,
    ranges: {
      ...triangle!.ranges,
      variables: [
        { ...first, transformed: { ...first!.transformed, subject: null }, unavailable_reason: reason },
        ...others,
      ],
    },
  };
  render(
    <SupportPanel execution={execution} result={result([support])} document={documentWith()} editable={false}
      onSaveNotes={async () => {}} />,
  );
  const ranges = screen.getByRole('table', { name: 'Faixas do avaliando' });
  expect(within(ranges).getByRole('cell', { name: `Indisponível: ${reason}` })).toBeInTheDocument();
});

it('aplica ao botão a regra do núcleo: dez caracteres não brancos', () => {
  render(
    <SupportPanel execution={execution} result={result([triangle])} document={documentWith()} editable
      onSaveNotes={async () => {}} />,
  );
  fireEvent.change(screen.getByLabelText('Observação'), { target: { value: 'a b c d e f g h i' } });
  expect(screen.getByText('Registrar anotação')).toBeDisabled();
  expect(screen.getByText(/caracteres não brancos/)).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText('Observação'), { target: { value: 'abcdefghij' } });
  expect(screen.getByText('Registrar anotação')).toBeEnabled();
});

it('preserva a ausência em execução anterior ao contrato', () => {
  render(
    <SupportPanel execution={execution} result={result([null])} document={documentWith()} editable
      onSaveNotes={async () => {}} />,
  );
  expect(screen.getByText(/anterior ao contrato de suporte/)).toBeInTheDocument();
  expect(screen.queryByText('Registrar anotação')).toBeNull();
});

it('registra anotação ancorada no bloco, na execução e no hash do suporte', async () => {
  const calls: [SupportNote[], string][] = [];
  render(
    <SupportPanel execution={execution} result={result([triangle])} document={documentWith()} editable
      onSaveNotes={async (notes, reason) => { calls.push([notes, reason]); }} />,
  );
  fireEvent.change(screen.getByLabelText('Observação'), {
    target: { value: 'Combinação pouco sustentada; recomendo nova coleta.' },
  });
  fireEvent.click(screen.getByText('Registrar anotação'));
  await waitFor(() => expect(calls).toHaveLength(1));
  const [notes, reason] = calls[0]!;
  expect(notes).toEqual([{
    subjectId: SUBJECTS[0]!, block: 'hull', note: 'Combinação pouco sustentada; recomendo nova coleta.',
    executionId: EXECUTION, resultHash: HASH, supportHash: triangle!.support_hash,
  }]);
  expect(reason).toContain(EXECUTION);
});
