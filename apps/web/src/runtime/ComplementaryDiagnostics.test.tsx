import { render, screen, within } from '@testing-library/react';
import { it, expect } from '#test';
import type { ComplementaryDiagnostics as Complement, RegressionMethodResult } from '@aimob/contracts';
import { ComplementaryDiagnostics } from './ComplementaryDiagnostics';

const complement = (): Complement => ({
  normality_bands: {
    available: true,
    unavailable_reason: null,
    total: 34,
    bands: [
      { limit: 1, count: 24, observed_percent: 70.58823529, theoretical_percent: 68 },
      { limit: 1.64, count: 30, observed_percent: 88.23529412, theoretical_percent: 90 },
      { limit: 1.96, count: 33, observed_percent: 97.05882353, theoretical_percent: 95 },
    ],
  },
  correlations: {
    scale: 'transformed',
    variables: ['valor_total', 'area', 'vocacao'],
    isolated: {
      valor_total: { valor_total: 1, area: 0.91, vocacao: -0.2 },
      area: { valor_total: 0.91, area: 1, vocacao: 0.85 },
      vocacao: { valor_total: -0.2, area: 0.85, vocacao: 1 },
    },
    high_threshold: 0.8,
    high_pairs: [{ first: 'area', second: 'vocacao', value: 0.85 }],
    partial_unavailable_reason: null,
  },
  estimate_scale_fit: {
    available: true,
    unavailable_reason: null,
    r_squared: 0.89861234,
    correlation: 0.94795166,
    standard_deviation: 637885.2312,
    degrees_of_freedom: 29,
  },
});

const result = (block: Complement, partial: RegressionMethodResult['partial_correlation_matrix']) =>
  ({
    r_squared: 0.9086,
    multiple_correlation_coefficient: 0.9532,
    dependent_transformation: 'sqrt',
    fit_statistics: { residual_standard_error: 155.16 },
    diagnostics: { normality: { statistic: 1.2345, p_value: 0.5394, message: 'Teste D’Agostino-Pearson.' } },
    partial_correlation_matrix: partial,
    complementary_diagnostics: block,
  }) as unknown as RegressionMethodResult;

const partial = {
  valor_total: { valor_total: 1, area: 0.9426, vocacao: -0.474 },
  area: { valor_total: 0.9426, area: 1, vocacao: 0.1 },
  vocacao: { valor_total: -0.474, area: 0.1, vocacao: 1 },
};

it('mostra as faixas com uma casa ao lado da normal e o teste junto', () => {
  render(<ComplementaryDiagnostics result={result(complement(), partial)} />);
  const bands = screen.getByRole('table', { name: 'Normalidade por faixas' });
  for (const text of ['70,6 %', '88,2 %', '97,1 %', '68,0 %', '90,0 %', '95,0 %', '24 de 34'])
    expect(within(bands).getByText(text)).toBeVisible();
  expect(screen.getByText(/K² = 1,2345; p = 0,5394/)).toBeVisible();
  expect(screen.getByText(/truncar os percentuais/)).toBeVisible();
});

it('destaca pares de independentes acima de 0,80 sem mexer no enquadramento', () => {
  render(<ComplementaryDiagnostics result={result(complement(), partial)} />);
  const matrix = screen.getByRole('table', { name: 'Correlações isoladas' });
  const marks = matrix.querySelectorAll('mark');
  expect(marks).toHaveLength(2);
  expect(marks[0]).toHaveTextContent('0,8500');
  expect(screen.getByRole('note')).toHaveTextContent('A.2.1.5.2');
  expect(screen.getByRole('note')).toHaveTextContent('não altera o enquadramento');
  const withY = screen.getByRole('table', { name: 'Correlações com a variável dependente' });
  const area = within(withY).getByText('area').closest('tr')!;
  expect(area).toHaveTextContent('0,9100');
  expect(area).toHaveTextContent('0,9426');
});

it('rotula o ajuste em R$ como descritivo e mostra as duas escalas', () => {
  render(<ComplementaryDiagnostics result={result(complement(), partial)} />);
  expect(
    screen.getByText(/descritivo — não é o R² do modelo e não entra no grau/),
  ).toBeVisible();
  const fit = screen.getByRole('table', { name: 'Ajuste nas duas escalas' });
  for (const text of ['0,9086', '0,8986', '0,9532', '0,9480', '155,1600', '637.885,23'])
    expect(within(fit).getByText(text)).toBeVisible();
});

it('anuncia a linha das faixas, das regressoras e das grandezas', () => {
  render(<ComplementaryDiagnostics result={result(complement(), partial)} />);
  const rowHeaders = (name: string) =>
    within(screen.getByRole('table', { name }))
      .getAllByRole('rowheader')
      .map(header => header.textContent);
  expect(rowHeaders('Normalidade por faixas')).toEqual(['±1', '±1,64', '±1,96']);
  expect(rowHeaders('Correlações com a variável dependente')).toEqual(['area', 'vocacao']);
  expect(rowHeaders('Ajuste nas duas escalas')).toEqual([
    'Coeficiente de determinação (R²)',
    'Coeficiente de correlação',
    'Desvio-padrão (n − p = 29 graus de liberdade)',
  ]);
});

it('sem variância residual mostra indisponível com motivo, nunca 0 %', () => {
  const base = complement();
  const block: Complement = {
    ...base,
    normality_bands: {
      ...base.normality_bands,
      available: false,
      unavailable_reason: 'Variância residual nula: os resíduos padronizados ficam indefinidos.',
      bands: base.normality_bands.bands.map(band => ({ ...band, count: null, observed_percent: null })),
    },
    correlations: {
      ...base.correlations,
      partial_unavailable_reason: 'Variância residual nula: as correlações parciais ficam indefinidas.',
    },
  };
  const unavailable = {
    ...result(block, {}),
    diagnostics: { normality: { statistic: null, p_value: null, message: 'Teste indisponível: exige variância.' } },
  } as unknown as RegressionMethodResult;
  render(<ComplementaryDiagnostics result={unavailable} />);
  expect(screen.getByText(/Indisponível: Variância residual nula: os resíduos/)).toBeVisible();
  expect(screen.getByText(/Indisponível: Teste indisponível/)).toBeVisible();
  expect(screen.queryByText('0,0 %')).toBeNull();
  expect(screen.getAllByText(/Indisponível: Variância residual nula: as correlações parciais/)).toHaveLength(2);
});

it('não renderiza nada para resultados anteriores ao diagnóstico', () => {
  const { container } = render(
    <ComplementaryDiagnostics result={{ ...result(complement(), {}), complementary_diagnostics: undefined } as RegressionMethodResult} />,
  );
  expect(container).toBeEmptyDOMElement();
});
