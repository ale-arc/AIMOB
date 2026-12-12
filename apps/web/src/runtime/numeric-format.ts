/** Number in pt-BR for calculation memories; very small or very large magnitudes go to
 * scientific notation, and an unavailable value says so instead of showing zero. */
export function formatNumeric(value: number | null, digits = 8, minimumDigits = 0): string {
  if (value === null) return 'Indisponível';
  return value.toLocaleString(
    'pt-BR',
    value !== 0 && (Math.abs(value) < 10 ** -digits || Math.abs(value) >= 1e15)
      ? { notation: 'scientific', maximumSignificantDigits: 12 }
      : { minimumFractionDigits: minimumDigits, maximumFractionDigits: digits },
  );
}

/** What a cell shows in place of a missing value. */
export const unavailable = (reason: string) => `Indisponível: ${reason}`;

/** A published number, or why it is unavailable (the reason the engine published, when it did).
 * `unit` follows the number only. */
export function formatOrReason(value: unknown, reason: string, digits = 8, unit = ''): string {
  return typeof value === 'number' ? `${formatNumeric(value, digits)}${unit}` : unavailable(reason);
}

/** Six significant digits: a small margin neither becomes zero nor changes side. */
export function formatSignificant(value: number): string {
  return value.toLocaleString('pt-BR', { maximumSignificantDigits: 6 });
}

export function formatSignificantOrReason(value: unknown, reason: string): string {
  return typeof value === 'number' ? formatSignificant(value) : unavailable(reason);
}

/** Money in pt-BR with two decimals; the unit stays with the caller. Accepts the core's canonical
 * decimal (with a point). A nonzero value under one cent goes to scientific notation, as in
 * `formatNumeric`, instead of showing zero. */
export function formatMoney(value: number | string): string {
  return formatNumeric(Number(value), 2, 2);
}
