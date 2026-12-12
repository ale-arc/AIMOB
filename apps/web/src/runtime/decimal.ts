/**
 * Leitor pt-BR único: vírgula decimal e ponto só como separador de milhar, em grupos de três.
 * Ponto fora desse papel é ambíguo e é recusado, nunca reinterpretado ("6.500" é 6500, não 6,5).
 * Espelha `crates/aimob-core/src/pt_br_decimal.rs`, que lê a importação no núcleo.
 */
export const howToWriteDecimal =
  'Use vírgula para decimais e ponto só para milhar, em grupos de três (ex.: 6.500,25 ou 6500,25).';

const ptBr = /^(-?)(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d+))?$/;

/** Converte o texto pt-BR em decimal canônico com ponto e sem separador de milhar. */
export function readDecimal(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) throw new Error('Valor numérico vazio.');
  const match = ptBr.exec(trimmed);
  if (!match) throw new Error(`Valor numérico inválido ou ambíguo: "${trimmed}". ${howToWriteDecimal}`);
  const [, sign = '', whole = '', fraction] = match;
  const digits = whole.replaceAll('.', '');
  return fraction === undefined ? `${sign}${digits}` : `${sign}${digits}.${fraction}`;
}

/** Lê o texto pt-BR como número finito. */
export function readNumber(text: string): number {
  const value = Number(readDecimal(text));
  if (!Number.isFinite(value)) throw new Error(`Valor numérico inválido: "${text.trim()}".`);
  return value;
}

/** Escreve um decimal canônico (ponto) na forma de entrada pt-BR, sem perder casas. */
export function toPtBrInput(canonical: string): string {
  return canonical.replace('.', ',');
}

/** Escreve um número de planilha na forma pt-BR que o leitor aceita sem ambiguidade. */
export function numberToPtBr(value: number): string {
  return toPtBrInput(plainDecimal(value));
}

/**
 * Decimal canônico (ponto, sem expoente) com os mesmos dígitos de `String(value)`.
 * `String` usa notação científica abaixo de 1e-6 e a partir de 1e21, que o leitor recusa.
 */
function plainDecimal(value: number): string {
  if (!Number.isFinite(value)) throw new Error(`Valor numérico inválido: "${String(value)}".`);
  const text = String(value);
  const match = /^(-?)(\d)(?:\.(\d+))?e([+-]\d+)$/.exec(text);
  if (!match) return text;
  const [, sign = '', lead = '', rest = '', exponent = '0'] = match;
  const digits = lead + rest;
  const point = 1 + Number(exponent);
  if (point <= 0) return `${sign}0.${'0'.repeat(-point)}${digits}`;
  if (point >= digits.length) return `${sign}${digits}${'0'.repeat(point - digits.length)}`;
  return `${sign}${digits.slice(0, point)}.${digits.slice(point)}`;
}

const ADOPTION_SCALE = 8;

/** Valor adotado: positivo, com até oito casas, a mesma precisão da guarda do Grau III. */
export function readAdoptedValue(text: string): string {
  const canonical = readDecimal(text);
  const [whole = '', fraction = ''] = canonical.split('.');
  if (canonical.startsWith('-') || fraction.length > ADOPTION_SCALE || scaled(canonical) === 0n) {
    throw new Error('Informe um valor positivo com até oito casas decimais.');
  }
  const digits = whole.replace(/^0+(?=\d)/, '');
  return fraction ? `${digits}.${fraction}` : digits;
}

/** Inteiro em unidades de 10⁻⁸: compara decimais canônicos sem arredondamento de `number`. */
export function scaled(canonical: string): bigint {
  const negative = canonical.startsWith('-');
  const [whole = '0', fraction = ''] = canonical.replace('-', '').split('.');
  const units = BigInt(whole + fraction.padEnd(ADOPTION_SCALE, '0').slice(0, ADOPTION_SCALE));
  return negative ? -units : units;
}

/** Soma exata de decimais canônicos, com qualquer número de casas e sem zeros à direita. */
export function sumDecimals(values: readonly string[]): string {
  const parts = values.map(value => {
    const [whole = '0', fraction = ''] = value.split('.');
    return { whole, fraction };
  });
  const scale = Math.max(0, ...parts.map(part => part.fraction.length));
  const total = parts.reduce(
    (sum, { whole, fraction }) => sum + BigInt(whole + fraction.padEnd(scale, '0')),
    0n,
  );
  const digits = (total < 0n ? -total : total).toString().padStart(scale + 1, '0');
  const point = digits.length - scale;
  const fraction = digits.slice(point).replace(/0+$/, '');
  return `${total < 0n ? '-' : ''}${digits.slice(0, point)}${fraction && `.${fraction}`}`;
}

/** Diferença exata `a − b` de decimais canônicos. */
export function subtractDecimals(a: string, b: string): string {
  return sumDecimals([a, b.startsWith('-') ? b.slice(1) : `-${b}`]);
}

/** Igualdade numérica de decimais canônicos ("6500" e "6500.00000000" são iguais). */
export function sameDecimal(a: string, b: string): boolean {
  return scaled(a) === scaled(b);
}
