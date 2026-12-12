import { describe, expect, it } from 'bun:test';
import {
  numberToPtBr,
  readAdoptedValue,
  readDecimal,
  readNumber,
  sameDecimal,
  scaled,
  sumDecimals,
  toPtBrInput,
} from './decimal';

describe('leitor decimal pt-BR', () => {
  it.each([
    ['6.500', '6500'],
    ['6.500,25', '6500.25'],
    ['1.234.567', '1234567'],
    ['6500,5', '6500.5'],
    ['6500', '6500'],
    ['  72,5 ', '72.5'],
    ['9.007.199.254.740.993,25', '9007199254740993.25'],
    ['-3,5', '-3.5'],
  ])('aceita %p como %p', (text, canonical) => {
    expect(readDecimal(text)).toBe(canonical);
  });

  it.each(['6.5', '6.50', '6,500.00', '6500.25', '1.2345', '12345.678', ',5', '6.500,', 'NaN', '1e5'])(
    'recusa %p dizendo como escrever',
    text => {
      expect(() => readDecimal(text)).toThrow('Valor numérico inválido ou ambíguo');
    },
  );

  it('recusa vazio e só espaços', () => {
    expect(() => readDecimal('')).toThrow('vazio');
    expect(() => readDecimal('   ')).toThrow('vazio');
  });

  it('lê número e escreve de volta em pt-BR sem perder casas', () => {
    expect(readNumber('6.500')).toBe(6500);
    expect(toPtBrInput('6523.41372915')).toBe('6523,41372915');
    expect(readDecimal(toPtBrInput('6523.41372915'))).toBe('6523.41372915');
    expect(numberToPtBr(650.125)).toBe('650,125');
  });

  it.each([
    [1e-7, '0,0000001'],
    [-2.5e-8, '-0,000000025'],
    [1e21, '1000000000000000000000'],
    [1.25e22, '12500000000000000000000'],
    [-0, '0'],
    [6500.25, '6500,25'],
  ])('escreve %p sem notação científica como %p, que o leitor aceita', (value, text) => {
    expect(numberToPtBr(value)).toBe(text);
    expect(readNumber(text)).toBe(value === 0 ? 0 : value);
  });

  it('recusa escrever número não finito', () => {
    expect(() => numberToPtBr(Number.NaN)).toThrow('inválido');
    expect(() => numberToPtBr(Infinity)).toThrow('inválido');
  });
});

describe('valor adotado', () => {
  it('aceita até oito casas, positivo, e devolve a forma canônica do núcleo', () => {
    expect(readAdoptedValue('6.500')).toBe('6500');
    expect(readAdoptedValue('6523,41372915')).toBe('6523.41372915');
    expect(readAdoptedValue('004,00')).toBe('4.00');
  });

  it('recusa zero, negativo e mais de oito casas', () => {
    for (const text of ['0', '0,00', '-1', '1,123456789']) {
      expect(() => readAdoptedValue(text)).toThrow('positivo com até oito casas');
    }
  });

  it('compara decimais canônicos sem arredondar', () => {
    expect(sameDecimal('6500', '6500.00000000')).toBe(true);
    expect(sameDecimal('6523.41372915', '6523.41372916')).toBe(false);
    expect(scaled('1.5') < scaled('1.50000001')).toBe(true);
  });
});

it.each([
  [[], '0'],
  [['0.1', '0.2'], '0.3'],
  [['1.50', '-1.5'], '0'],
  [['-0.75', '0.5'], '-0.25'],
  [['9007199254740993', '0.0000000000000000000000000001'], '9007199254740993.0000000000000000000000000001'],
])('soma %p exatamente como %p', (values, total) => {
  expect(sumDecimals(values)).toBe(total);
});
