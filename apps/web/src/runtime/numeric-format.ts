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

/** A published number, or why it is unavailable (the reason the engine published, when it did).
 * `unit` follows the number only. */
export function formatOrReason(value: unknown, reason: string, digits = 8, unit = ''): string {
  return typeof value === 'number' ? `${formatNumeric(value, digits)}${unit}` : `Indisponível: ${reason}`;
}

/** Significant digits: a small margin neither becomes zero nor changes side. */
export function formatSignificantOrReason(value: unknown, reason: string, digits = 6): string {
  return typeof value === 'number'
    ? value.toLocaleString('pt-BR', { maximumSignificantDigits: digits })
    : `Indisponível: ${reason}`;
}

/** Money in pt-BR, always with two decimals; the unit stays with the caller. Accepts the core's
 * canonical decimal (with a point). */
export function formatMoney(value: number | string): string {
  return formatNumeric(Number(value), 2, 2);
}
