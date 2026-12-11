/** Number in pt-BR for calculation memories; very small or very large magnitudes go to
 * scientific notation, and an unavailable value says so instead of showing zero. */
export function formatNumeric(value: number | null, digits = 8): string {
  if (value === null) return 'Indisponível';
  return value.toLocaleString(
    'pt-BR',
    value !== 0 && (Math.abs(value) < 10 ** -digits || Math.abs(value) >= 1e15)
      ? { notation: 'scientific', maximumSignificantDigits: 12 }
      : { maximumFractionDigits: digits },
  );
}

/** A published number, or why it is unavailable (the reason the engine published, when it did). */
export function formatOrReason(value: unknown, reason: string, digits = 8): string {
  return typeof value === 'number' ? formatNumeric(value, digits) : `Indisponível: ${reason}`;
}
