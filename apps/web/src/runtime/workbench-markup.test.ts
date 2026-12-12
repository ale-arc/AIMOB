import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { expect, it } from '#test';

/**
 * Source scans for what the workbench renders: no raw JSON, one formatter per kind of number, and
 * scoped table headers.
 *
 * The workbench never renders raw JSON: published fields go through labelled tables
 * (`PublishedFields` for the open parts). This scan keeps `runtime-json` and a rendered
 * `JSON.stringify` from coming back. `JSON.stringify` as a React key or in logic stays allowed.
 * It also keeps one numeric formatter (`numeric-format.ts`) and no bare "—" for a missing value,
 * one money formatter (`formatMoney`, same module), and requires `scope` on every `th` of `apps/web/src`, so screen readers tie cells to headers.
 */
const root = import.meta.dir;
const webRoot = join(root, '..');

function sources(dir: string, extension: RegExp): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === 'fixtures' ? [] : sources(path, extension);
    return extension.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
  });
}

const offenders = (extension: RegExp, patterns: RegExp[], allowed: string[] = [], base = root) =>
  sources(base, extension)
    .filter(path => !allowed.includes(relative(base, path)))
    .flatMap(path => {
      const source = readFileSync(path, 'utf8');
      return patterns.filter(pattern => pattern.test(source)).map(pattern => `${relative(base, path)} · ${pattern}`);
    });

const RENDERED_JSON = [
  /runtime-json/,
  // `>{JSON.stringify(` or `{JSON.stringify(` opening a JSX child or a <pre>.
  /(?:>|^)\s*\{\s*JSON\.stringify\(/m,
  /<pre\b/,
];

/** A second number formatter (pt-BR with a fraction limit) or a dash standing for a missing value. */
const NUMBER_FORMATTER = /toLocaleString\(\s*['"]pt-BR['"]\s*,\s*\{\s*maximum(?:Fraction|Significant)Digits/;
const BARE_DASH = /['"]—['"]/;

/**
 * A second money formatter: two fixed decimals (by option, by `formatNumeric` or by `toFixed`), the
 * `currency` style, `Intl.NumberFormat`, or a local `money` that formats a number. Costs and income print the core's `display2` text through
 * `formatExact`, with no rounding on screen, so a `money` over it is not a formatter.
 */
const MONEY_FORMATTER =
  /minimumFractionDigits:\s*2\b|style:\s*['"]currency['"]|Intl\.NumberFormat|\.toFixed\(|formatNumeric\([^;\n]*,\s*2\s*,\s*2\s*\)|\bmoney\s*=[^;]*(?:formatNumeric|toLocaleString)\(/;

/** A `th` opened without a literal `scope`. Put `scope` first: the scan stops at the first `>`, even in `=>`. */
const UNSCOPED_HEADER = /<th\b(?![^>]*\sscope="(?:col|row)(?:group)?")/;

it('a bancada não renderiza JSON cru', () => {
  expect(offenders(/\.tsx$/, RENDERED_JSON)).toEqual([]);
});

it('a varredura enxerga o padrão que proíbe', () => {
  const caught = (source: string) => RENDERED_JSON.some(pattern => pattern.test(source));
  expect(caught('<pre className="runtime-json">{x}</pre>')).toBe(true);
  expect(caught('<td>\n  {JSON.stringify(value, null, 2)}\n</td>')).toBe(true);
  expect(caught('<li key={JSON.stringify(item.states)}>')).toBe(false);
});

it('a bancada tem um só formatador numérico e nenhum "—" no lugar do motivo', () => {
  expect(offenders(/\.tsx?$/, [NUMBER_FORMATTER, BARE_DASH], ['numeric-format.ts'])).toEqual([]);
});

it('a varredura enxerga o formatador paralelo e o travessão sem motivo', () => {
  expect(NUMBER_FORMATTER.test("value.toLocaleString('pt-BR', { maximumFractionDigits: 4 })")).toBe(true);
  expect(NUMBER_FORMATTER.test("Number(x).toLocaleString('pt-BR', { minimumFractionDigits: 2 })")).toBe(false);
  expect(NUMBER_FORMATTER.test("value.toLocaleString('pt-BR', { maximumSignificantDigits: 6 })")).toBe(true);
  expect(BARE_DASH.test("{value || '—'}")).toBe(true);
  expect(BARE_DASH.test('`${row.id} — ${row.description}`')).toBe(false);
});

it('a bancada tem um só formatador de moeda', () => {
  expect(offenders(/\.tsx?$/, [MONEY_FORMATTER], ['numeric-format.ts'])).toEqual([]);
});

it('a varredura enxerga o formatador de moeda paralelo', () => {
  const caught = (source: string) => MONEY_FORMATTER.test(source);
  expect(caught("Number(x).toLocaleString('pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: 2 })")).toBe(true);
  expect(caught("x.toLocaleString('pt-BR', { style: 'currency', currency: 'BRL' })")).toBe(true);
  expect(caught("new Intl.NumberFormat('pt-BR')")).toBe(true);
  expect(caught('const money = (value: number) => formatNumeric(value, 2);')).toBe(true);
  expect(caught('const brl = (value: number) => formatNumeric(value, 2, 2);')).toBe(true);
  expect(caught('value.toFixed(2)')).toBe(true);
  expect(caught('formatNumeric(value, 2)')).toBe(false);
  expect(caught('const money = (amount: Published) => formatExact(amount.display2);')).toBe(false);
  expect(caught('formatMoney(value)')).toBe(false);
});

it('todo th da bancada declara scope', () => {
  expect(offenders(/\.tsx$/, [UNSCOPED_HEADER], [], webRoot)).toEqual([]);
});

it('a varredura enxerga o th sem scope', () => {
  expect(UNSCOPED_HEADER.test('<th>Elemento</th>')).toBe(true);
  expect(UNSCOPED_HEADER.test('<th\n  key={name}\n>')).toBe(true);
  expect(UNSCOPED_HEADER.test('<th scope="col">A</th><th>B</th>')).toBe(true);
  expect(UNSCOPED_HEADER.test('<th scope="">A</th>')).toBe(true);
  expect(UNSCOPED_HEADER.test('<thead>')).toBe(false);
  expect(UNSCOPED_HEADER.test('<th\n  scope="row"\n  colSpan={4}\n>')).toBe(false);
});
