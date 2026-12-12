import type { IncomeScheduleProjection } from '@aimob/contracts';
import { sumDecimals } from './decimal';

/** Ano do cronograma contado da data-base, com os meses que ele cobre. */
export type YearSpan = Pick<
  IncomeScheduleProjection['years'][number],
  'year' | 'firstMonth' | 'lastMonth' | 'complete'
>;

/**
 * Anos de um horizonte, na mesma divisão da consolidação anual do núcleo: o ano *n* cobre os meses
 * 12(n−1)+1 a 12n, contados da data-base e não do calendário. O período zero fica fora dos anos, e
 * o último é parcial quando o horizonte não fecha doze meses.
 */
export function yearSpans(horizonMonths: number): YearSpan[] {
  return Array.from({ length: Math.ceil(horizonMonths / 12) }, (_, index) => {
    const lastMonth = Math.min((index + 1) * 12, horizonMonths);
    return {
      year: index + 1,
      firstMonth: index * 12 + 1,
      lastMonth,
      complete: lastMonth === (index + 1) * 12,
    };
  });
}

/** Meses de um ano, entre os períodos publicados; o período zero não entra em nenhum. */
export function monthsOf<Period extends { month: number }>(
  { firstMonth, lastMonth }: YearSpan,
  periods: readonly Period[],
): Period[] {
  return periods.filter(({ month }) => month >= firstMonth && month <= lastMonth);
}

/** Soma exata de valores já apresentados em duas casas, devolvida também com duas casas. */
export function sumDisplayed(values: readonly string[]): string {
  const [whole = '0', fraction = ''] = sumDecimals(values).split('.');
  return `${whole}.${fraction.padEnd(2, '0')}`;
}
