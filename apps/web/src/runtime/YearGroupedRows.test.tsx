import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { incomeDcfValuationSchema, incomeScheduleProjectionSchema } from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { sumDecimals } from './decimal';
import { IncomeDcfView } from './IncomeDcf';
import { IncomeScheduleProjectionView } from './IncomeSchedule';
import { formatExact } from './income-schedule';
import { monthsOf, sumDisplayed, yearSpans } from './income-years';

const projection = Schema.decodeUnknownSync(incomeScheduleProjectionSchema)(
  fixtures.responses.incomeSchedule,
);
const valuation = Schema.decodeUnknownSync(incomeDcfValuationSchema)(fixtures.responses.incomeDcf);

/** Centavos como decimal em texto, para montar meses distintos sem ponto flutuante. */
const cents = (value: number) =>
  `${String(Math.floor(value / 100))}.${String(value % 100).padStart(2, '0')}`;
/** Valor distinto por mês; em binário, somas destes decimais não são exatas. */
const monthAmount = (month: number) => cents(month * 110 + 7);

function longProjection(horizonMonths: number): typeof projection {
  const [initial, sample] = projection.periods;
  if (!initial || !sample) throw new Error('fixture');
  const periods = Array.from({ length: horizonMonths }, (_, index) => {
    const amount = monthAmount(index + 1);
    return { ...sample, month: index + 1, amount: { exact: amount, display2: amount } };
  });
  const years = yearSpans(horizonMonths).map(span => {
    const total = sumDisplayed(
      periods.slice(span.firstMonth - 1, span.lastMonth).map(period => period.amount.exact),
    );
    return { ...span, total: { exact: total, display2: total } };
  });
  return { ...projection, horizonMonths, periods: [initial, ...periods], years };
}

function longValuation(horizonMonths: number): typeof valuation {
  const [initial, sample] = valuation.periods;
  if (!initial || !sample) throw new Error('fixture');
  const periods = Array.from({ length: horizonMonths }, (_, index) => {
    const amount = monthAmount(index + 1);
    return {
      ...sample,
      month: index + 1,
      cashFlow: { exact: amount, display2: amount },
      presentValue: { ...sample.presentValue, display2: amount },
    };
  });
  return { ...valuation, horizonMonths, periods: [initial, ...periods] };
}

const table = (name: string) => within(screen.getByRole('table', { name }));
const bodyRows = (name: string) => table(name).getAllByRole('row').slice(1);
const cellTexts = (row: HTMLElement) =>
  within(row)
    .getAllByRole('cell')
    .map(cell => cell.textContent);

it('divide o horizonte em anos da data-base, com o último parcial', () => {
  expect(yearSpans(1200)).toHaveLength(100);
  expect(yearSpans(12)).toEqual([{ year: 1, firstMonth: 1, lastMonth: 12, complete: true }]);
  expect(yearSpans(13)[1]).toEqual({ year: 2, firstMonth: 13, lastMonth: 13, complete: false });
  // A mesma divisão que o núcleo publica no cronograma.
  expect(yearSpans(projection.horizonMonths)).toEqual(
    projection.years.map(({ total: _, ...span }) => span),
  );
});

it('soma valores apresentados sem ponto flutuante e mantém duas casas', () => {
  expect(sumDisplayed(['0.10', '0.20'])).toBe('0.30');
  expect(sumDisplayed(['9007199254740993.00', '-0.01'])).toBe('9007199254740992.99');
  expect(sumDisplayed(['1.50', '-1.50'])).toBe('0.00');
});

it.each([
  ['Fluxos por instante', () => <IncomeScheduleProjectionView projection={longProjection(1200)} />, 0],
  ['Fluxos descontados', () => <IncomeDcfView valuation={longValuation(1200)} />, 1],
] as const)('%s: 1201 períodos desenham 100 anos e abrem os meses do ano', (name, view, extra) => {
  render(view());
  // Período zero, 100 anos e, no DCF, o residual.
  expect(bodyRows(name)).toHaveLength(101 + extra);
  expect(bodyRows(name)[0]).toHaveTextContent(/^Inicial/);

  const toggle = table(name).getByRole('button', { name: 'Ano 2: meses 13 a 24' });
  expect(toggle).toHaveAttribute('aria-expanded', 'false');
  fireEvent.click(toggle);
  expect(toggle).toHaveAttribute('aria-expanded', 'true');

  const rows = bodyRows(name);
  expect(rows).toHaveLength(113 + extra);
  const months = rows.slice(3, 15);
  expect(months.map(row => within(row).getByRole('rowheader').textContent)).toEqual(
    Array.from({ length: 12 }, (_, index) => String(index + 13)),
  );
  // O total exibido é a soma dos meses exibidos, na última coluna das duas tabelas.
  const shown = months.map(row => cellTexts(row).at(-1) ?? '');
  const canonical = shown.map(text => text.replaceAll('.', '').replace(',', '.'));
  const total = cellTexts(rows[2]!).at(-1) ?? '';
  expect(total.replaceAll('.', '').replace(',', '.')).toBe(sumDisplayed(canonical));
  expect(total).toBe('245,04');

  fireEvent.click(toggle);
  expect(bodyRows(name)).toHaveLength(101 + extra);
});

it('o último ano incompleto diz que é parcial e mostra só os seus meses', () => {
  render(<IncomeDcfView valuation={longValuation(14)} />);
  fireEvent.click(
    table('Fluxos descontados').getByRole('button', { name: 'Ano 2: meses 13 a 14 (parcial)' }),
  );
  const headers = table('Fluxos descontados').getAllByRole('rowheader');
  expect(headers.map(header => header.textContent)).toEqual([
    'Inicial',
    'Ano 1: meses 1 a 12',
    'Ano 2: meses 13 a 14 (parcial)',
    '13',
    '14',
    'Residual',
  ]);
});

it('com meio centavo, o DCF soma as linhas apresentadas e as duas tabelas avisam da diferença', () => {
  const long = longValuation(12);
  const cashFlow = { exact: '0.005', display2: '0.01' };
  render(
    <IncomeDcfView
      valuation={{ ...long, periods: long.periods.map(period => ({ ...period, cashFlow })) }}
    />,
  );
  expect(cellTexts(bodyRows('Fluxos descontados')[1]!)[1]).toBe('0,12');
  expect(screen.getByText(/pode diferir em centavos da consolidação anual/)).toBeVisible();
  render(<IncomeScheduleProjectionView projection={projection} />);
  expect(screen.getByText(/pode diferir em centavos da soma dos meses/)).toBeVisible();
});

it('o total publicado pelo núcleo no cronograma é a soma exata dos meses', () => {
  for (const year of projection.years) {
    const months = monthsOf(year, projection.periods);
    expect(sumDecimals(months.map(period => period.amount.exact))).toBe(year.total.exact);
  }
  render(<IncomeScheduleProjectionView projection={projection} />);
  const [, year] = bodyRows('Fluxos por instante');
  expect(cellTexts(year!)).toEqual([
    'Total do ano',
    formatExact(projection.years[0]!.total.exact),
    formatExact(projection.years[0]!.total.display2),
  ]);
});
