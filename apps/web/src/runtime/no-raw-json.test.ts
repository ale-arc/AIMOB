import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { expect, it } from '#test';

/**
 * The workbench never renders raw JSON: published fields go through labelled tables
 * (`PublishedFields` for the open parts). This scan keeps `runtime-json` and a rendered
 * `JSON.stringify` from coming back. `JSON.stringify` as a React key or in logic stays allowed.
 */
const root = import.meta.dir;

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === 'fixtures' ? [] : sources(path);
    return /\.tsx$/.test(entry.name) && !/\.test\.tsx$/.test(entry.name) ? [path] : [];
  });
}

const RENDERED_JSON = [
  /runtime-json/,
  // `>{JSON.stringify(` or `{JSON.stringify(` opening a JSX child or a <pre>.
  /(?:>|^)\s*\{\s*JSON\.stringify\(/m,
  /<pre\b/,
];

it('a bancada não renderiza JSON cru', () => {
  const offenders = sources(root).flatMap(path => {
    const source = readFileSync(path, 'utf8');
    return RENDERED_JSON.filter(pattern => pattern.test(source)).map(
      pattern => `${relative(root, path)} · ${pattern}`,
    );
  });
  expect(offenders).toEqual([]);
});

it('a varredura enxerga o padrão que proíbe', () => {
  const caught = (source: string) => RENDERED_JSON.some(pattern => pattern.test(source));
  expect(caught('<pre className="runtime-json">{x}</pre>')).toBe(true);
  expect(caught('<td>\n  {JSON.stringify(value, null, 2)}\n</td>')).toBe(true);
  expect(caught('<li key={JSON.stringify(item.states)}>')).toBe(false);
});
