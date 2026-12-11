import type { IncomeSchedule, IncomeSource } from '@aimob/contracts';

/** Decimal exato em texto para a leitura em pt-BR, sem passar por ponto flutuante. */
export function formatExact(text: string): string {
  const negative = text.startsWith('-');
  const [whole = '0', fraction] = (negative ? text.slice(1) : text).split('.');
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
  return `${negative ? '-' : ''}${grouped}${fraction ? `,${fraction}` : ''}`;
}

export const regimeLabels = { real: 'Real', nominal: 'Nominal' } as const;
export const periodLabels = { monthly: 'Mensal', annual: 'Anual' } as const;

export const pendingSource =(statement: string): IncomeSource => ({ state: 'pending', statement });

/** Taxa em texto decimal igual a zero ou negativa. */
export const nonpositive = (value: string) => /^-/.test(value) || /^0(\.0+)?$/.test(value);

/** Premissas iniciais: tudo pendente, na data-base do caso, sem taxa declarada. */
export function newIncomeSchedule(baseDate: string): IncomeSchedule {
  return {
    monetaryBasis: { currency: 'BRL', baseDate, regime: 'real' },
    horizonMonths: 12,
    initialFlow: '0',
    monthlyFlows: Array.from({ length: 12 }, () => '0'),
    flowsSource: pendingSource('Fluxos ainda sem fonte declarada.'),
  };
}
