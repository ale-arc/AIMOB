/** Tolerant reading of the open (untyped) parts of a method result: a missing or mistyped
 * field reads as `undefined`, never as an invented value. */
export type Json = unknown;

export const isRecord = (value: Json): value is Record<string, Json> =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

export function field(value: Json, ...path: string[]): Json {
  for (const key of path) {
    if (!isRecord(value)) return undefined;
    value = value[key];
  }
  return value;
}

export const text = (value: Json) => (typeof value === 'string' ? value : undefined);

/** Structural equality of two decoded JSON values (key order ignored). */
export function sameJson(left: Json, right: Json): boolean {
  if (left === right) return true;
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((item, index) => sameJson(item, right[index]))
    );
  }
  if (!isRecord(left) || !isRecord(right)) return false;
  const keys = Object.keys(left);
  return (
    keys.length === Object.keys(right).length &&
    keys.every(key => key in right && sameJson(left[key], right[key]))
  );
}
