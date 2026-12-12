import type { RegressionMethodResult } from '@aimob/contracts';

/** Why the engine left a regression field out (`numeric_availability`), when it said so. */
export const numericUnavailableReason = (result: RegressionMethodResult, field: string): string | null => {
  const availability = (result.diagnostics as Record<string, unknown> | undefined)?.numeric_availability as
    | { unavailable_reason?: unknown; fields?: unknown }
    | undefined;
  const fields = Array.isArray(availability?.fields) ? availability.fields : [];
  const reason = availability?.unavailable_reason;
  return fields.includes(field) && typeof reason === 'string' && reason.trim() ? reason : null;
};
