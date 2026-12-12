import { expect, it } from '#test';
import { formatMoney, formatOrReason, formatSignificantOrReason } from './numeric-format';

it('escreve dinheiro com duas casas, do número ou do decimal canônico do núcleo', () => {
  expect(formatMoney(6442.4)).toBe('6.442,40');
  expect(formatMoney('6500')).toBe('6.500,00');
  expect(formatMoney('6500.12345678')).toBe('6.500,12');
  expect(formatMoney(0)).toBe('0,00');
});

it('não mostra como zero um valor não nulo abaixo de um centavo', () => {
  expect(formatMoney('0.001')).not.toBe('0,00');
});

it('acompanha o número da unidade e troca o ausente pelo motivo', () => {
  expect(formatOrReason(12.345, 'motivo', 2, ' %')).toBe('12,35 %');
  expect(formatOrReason(null, 'motivo', 2, ' %')).toBe('Indisponível: motivo');
  expect(formatSignificantOrReason(-0.00001234567, 'motivo')).toBe('-0,0000123457');
  expect(formatSignificantOrReason(undefined, 'motivo')).toBe('Indisponível: motivo');
});
