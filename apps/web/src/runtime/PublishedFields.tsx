import { isRecord, text, type Json } from './json-read';
import { formatNumeric } from './numeric-format';

/**
 * Open (untyped) fields an engine result or a stored document publishes, as a labelled table: one
 * row per leaf (`a.b.0`), never raw JSON. A missing value carries the reason published beside it
 * (`<key>_unavailable_reason`, `unavailable_reason` or `reason`).
 */

const NO_VALUE = 'sem valor publicado';

const reasonFor = (holder: Record<string, Json>, key: string) =>
  text(holder[`${key}_unavailable_reason`]) ?? text(holder.unavailable_reason) ?? text(holder.reason);

const join = (path: string, key: string) => (path ? `${path}.${key}` : key);

function shown(value: Json, reason: string | undefined): string {
  if (value === null || value === undefined) return `Indisponível: ${reason ?? NO_VALUE}`;
  if (typeof value === 'number') return formatNumeric(value);
  if (typeof value === 'boolean') return value ? 'sim' : 'não';
  return String(value);
}

/** Flattened `[path, shown value]` leaves of an open JSON value. */
export function publishedLeaves(value: Json, path = '', reason?: string): [string, string][] {
  if (Array.isArray(value))
    return value.length
      ? value.flatMap((item, index) => publishedLeaves(item, join(path, String(index))))
      : [[path, 'Lista vazia']];
  if (isRecord(value)) {
    const entries = Object.entries(value);
    return entries.length
      ? entries.flatMap(([key, item]) => publishedLeaves(item, join(path, key), reasonFor(value, key)))
      : [[path, 'Sem campos publicados']];
  }
  return [[path, shown(value, reason)]];
}

export function PublishedFields({ caption, value }: { caption: string; value: Json }) {
  const empty =
    value === null ||
    value === undefined ||
    (Array.isArray(value) && value.length === 0) ||
    (isRecord(value) && Object.keys(value).length === 0);
  if (empty) return <p>{caption}: nenhum campo publicado.</p>;
  return (
    <div className="runtime-table-wrap">
      <table>
        <caption>{caption}</caption>
        <thead>
          <tr>
            <th scope="col">Campo</th>
            <th scope="col">Valor publicado</th>
          </tr>
        </thead>
        <tbody>
          {publishedLeaves(value).map(([path, shownValue]) => (
            <tr key={path}>
              <th scope="row">{path || 'Valor'}</th>
              <td>{shownValue}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
