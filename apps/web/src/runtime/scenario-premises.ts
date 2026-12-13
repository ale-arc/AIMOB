/**
 * Premissas de um cenário diante da família de origem: em que diferem dela e o que herdaram de uma
 * versão anterior. É leitura do rascunho; quem confere a revisão é o núcleo.
 */
import {
  exactDecimalPattern,
  type IncomeScenarioDimension,
  type IncomeScenarioFamily,
} from '@aimob/contracts';

type Tree = Record<string, unknown>;
type DimensionPremise = { dimension: IncomeScenarioDimension; path: string; label: string };

const premise = (
  dimension: IncomeScenarioDimension,
  path: string,
  label: string,
): DimensionPremise => ({ dimension, path, label });

/** Premissas que cada dimensão varia, como o contrato `urban-income-scenarios@1.0.0` as lista. */
export const dimensionPremises: Record<IncomeScenarioFamily, readonly DimensionPremise[]> = {
  capitalization: [
    premise('rate', '/capitalization/capitalizationRate/value', 'Taxa de capitalização'),
    premise('rent_or_price', '/capitalization/income/grossMonthlyRent', 'Aluguel bruto mensal'),
    premise('vacancy', '/capitalization/income/vacancyRate', 'Vacância'),
    premise('default', '/capitalization/income/defaultRate', 'Inadimplência'),
    premise('cost', '/capitalization/income/expenses/*/amount', 'Valor mensal de'),
    premise('recovery', '/capitalization/income/recoveries/*/amount', 'Valor recuperado de'),
  ],
  dcf: [
    premise('rate', '/schedule/discountRate/value', 'Taxa de desconto'),
    premise('cash_flows', '/schedule/initialFlow', 'Fluxo inicial'),
    premise('cash_flows', '/schedule/monthlyFlows/*', 'Fluxo do mês'),
    premise('residual', '/dcf/residual/grossSalePrice', 'Preço bruto de venda'),
    premise('residual', '/dcf/residual/exitExpenses/*/amount', 'Valor de'),
    premise('residual', '/dcf/residual/monthlyNetIncome/*', 'Renda posterior do mês'),
    premise('residual', '/dcf/residual/exitCapitalizationRate/value', 'Taxa de saída'),
  ],
  involutive: [
    premise('rate', '/involutive/discountRate/value', 'Taxa de desconto'),
    premise('rent_or_price', '/involutive/project/products/*/unitPrice', 'Preço unitário de'),
    premise('cost', '/involutive/project/budgets/*/amount', 'Valor de'),
    premise('cost', '/involutive/payments/*/amount', 'Valor de'),
    premise('absorption', '/involutive/sales/*/quantity', 'Quantidade de'),
    premise('timing', '/involutive/horizonMonths', 'Horizonte em meses'),
    premise('timing', '/involutive/sales/*/month', 'Mês de'),
    premise('timing', '/involutive/payments/*/month', 'Mês de'),
    premise('timing', '/involutive/acquisitionCharges/*/month', 'Mês de'),
    premise('residual', '/involutive/residual/exitExpenses/*/amount', 'Valor de'),
    premise('residual', '/involutive/residual/monthlyNetIncome/*', 'Renda posterior do mês'),
    premise('residual', '/involutive/residual/exitCapitalizationRate/value', 'Taxa de saída'),
    premise('acquisition', '/involutive/acquisitionCharges/*/coefficient', 'Coeficiente de'),
  ],
};

/**
 * Fontes e justificativas, com as premissas do mesmo objeto que cada uma fundamenta. `source`
 * fundamenta os valores simples ao lado dela; as de lista vazia valem por si.
 */
const groundedBy: Record<string, 'siblings' | readonly string[]> = {
  source: 'siblings',
  rentSource: ['rentalBasis', 'grossMonthlyRent'],
  vacancySource: ['vacancyRate'],
  defaultSource: ['defaultRate'],
  flowsSource: ['initialFlow', 'monthlyFlows'],
  saleSource: ['grossSalePrice'],
  incomeSource: ['monthlyNetIncome'],
  nonpositiveJustification: ['value'],
  stabilization: [],
  justification: [],
};
/** Chaves de fonte e justificativa, as mesmas que o motor não conta como premissa. */
export const evidenceKeys = Object.keys(groundedBy);
const isEvidence = (key: string) => Object.hasOwn(groundedBy, key);

const isTree = (value: unknown): value is Tree =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

/** Taxas declaradas: valor e período são uma premissa só, que nunca muda de período. */
const isRateKey = (key: string | undefined) =>
  key === 'capitalizationRate' || key === 'discountRate' || key === 'exitCapitalizationRate';
const ratePart = ({ value, period }: Tree): Tree => ({ value, period });
const withoutRatePart = ({ value: _value, period: _period, ...rest }: Tree): Tree => rest;

type Row = Tree & { id: string };
const isRows = (value: unknown): value is readonly Row[] =>
  Array.isArray(value) && value.every(item => isTree(item) && typeof item.id === 'string');

const keysOf = (...trees: readonly Tree[]) => [...new Set(trees.flatMap(tree => Object.keys(tree)))];
const byId = (rows: readonly Row[]) => new Map(rows.map(row => [row.id, row]));

/** Igualdade de conteúdo, sem depender da ordem das chaves. */
export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((item, index) => same(item, b[index]));
  }
  return isTree(a) && isTree(b) && keysOf(a, b).every(key => same(a[key], b[key]));
}

/** Listas que são conjuntos: valem os elementos, não a posição. */
const isSetKey = (key: string | undefined) => key === 'retainedProductIds' || key === 'scopeKeys';

function rebaseSet(before: readonly unknown[], now: readonly unknown[], own: readonly unknown[]) {
  const kept = now.filter(item => own.includes(item) || !before.includes(item));
  return [...kept, ...own.filter(item => !before.includes(item) && !now.includes(item))];
}

/** Quem cita cada lista de linhas, pela chave da citação. */
const citedBy: Record<string, readonly string[]> = {
  expenses: ['expenseId'],
  products: ['productId', 'retainedProductIds'],
  budgets: ['budgetId'],
};

/** Troca identificadores de uma lista de linhas em toda a declaração, com quem os cita. */
function renameRows(value: unknown, list: string, names: ReadonlyMap<string, string>): unknown {
  const renamed = (id: unknown) => names.get(id as string) ?? id;
  const visit = (node: unknown, key?: string): unknown => {
    if (citedBy[list]?.includes(key ?? '')) {
      return Array.isArray(node) ? node.map(renamed) : renamed(node);
    }
    if (Array.isArray(node)) {
      return node.map(item =>
        key === list && isTree(item) ? { ...item, id: renamed(item.id) } : visit(item),
      );
    }
    if (!isTree(node)) return node;
    return Object.fromEntries(Object.entries(node).map(([name, item]) => [name, visit(item, name)]));
  };
  return visit(value);
}

/** Listas de linhas da declaração, pelo nome da chave. */
function rowLists(value: unknown): readonly (readonly [string, readonly Row[]])[] {
  if (!isTree(value)) return [];
  return Object.entries(value).flatMap(([key, item]) =>
    isRows(item) ? [[key, item] as const] : rowLists(item),
  );
}

/**
 * Linha própria do cenário que nasceu com o identificador que o base deu depois a outra: ela
 * recebe um livre, para que as duas fiquem.
 */
function separateRows<Value>(before: Value, now: Value, own: Value): Value {
  const [beforeLists, nowLists] = [new Map(rowLists(before)), new Map(rowLists(now))];
  return rowLists(own).reduce<Value>((next, [list, rows]) => {
    const [previous, current] = [byId(beforeLists.get(list) ?? []), byId(nowLists.get(list) ?? [])];
    const taken = new Set([...previous.keys(), ...current.keys(), ...byId(rows).keys()]);
    const names = new Map<string, string>();
    for (const row of rows) {
      if (previous.has(row.id) || !current.has(row.id) || same(row, current.get(row.id))) continue;
      let index = 2;
      while (taken.has(`${row.id}-${index}`)) index += 1;
      names.set(row.id, `${row.id}-${index}`);
      taken.add(`${row.id}-${index}`);
    }
    return names.size ? (renameRows(next, list, names) as Value) : next;
  }, own);
}

function rebaseRows(before: readonly Row[], now: readonly Row[], own: readonly Row[]): Row[] {
  const [beforeById, nowById, ownById] = [byId(before), byId(now), byId(own)];
  const following = now.flatMap(row => {
    const [previous, kept] = [beforeById.get(row.id), ownById.get(row.id)];
    if (!kept) return previous ? [] : [row];
    return [previous ? rebase(previous, row, kept) : kept];
  });
  return [...following, ...own.filter(row => !beforeById.has(row.id) && !nowById.has(row.id))];
}

/** Lista por posição (um valor por mês): o comprimento próprio do cenário permanece. */
function rebaseList(
  before: readonly unknown[],
  now: readonly unknown[],
  own: readonly unknown[],
): unknown[] {
  const length = own.length === before.length ? now.length : own.length;
  return Array.from({ length }, (_, index) => {
    if (index >= own.length) return now[index];
    const shared = index < before.length && index < now.length;
    return shared ? rebase(before[index], now[index], own[index]) : own[index];
  });
}

function rebaseTree(before: Tree, now: Tree, own: Tree): Tree {
  const keys = keysOf(own, now);
  const premises: Tree = {};
  for (const key of keys) {
    if (!isEvidence(key)) premises[key] = rebase(before[key], now[key], own[key], key);
  }
  const siblings = keys.filter(key => !isEvidence(key) && typeof now[key] !== 'object');
  const evidence = (key: string) => {
    const grounded = groundedBy[key] === 'siblings' ? siblings : (groundedBy[key] ?? []);
    const follows =
      same(own[key], before[key]) && grounded.every(item => same(premises[item], now[item]));
    return follows ? now[key] : own[key];
  };
  return Object.fromEntries(
    keys
      .map(key => [key, isEvidence(key) ? evidence(key) : premises[key]] as const)
      .filter(([, value]) => value !== undefined),
  );
}

/**
 * Readota o base na declaração inteira: mescla as três versões depois de separar as linhas
 * próprias que coincidem em identificador com as que o base ganhou.
 */
export const rebasePremises = <Value>(before: Value, now: Value, own: Value): Value =>
  same(before, now) ? own : rebase(before, now, separateRows(before, now, own));

/**
 * Mescla de três versões: o que `own` herdou de `before` passa a ser o de `now`, e o que varia permanece.
 * A estrutura herdada segue o base, mesmo com variação dentro dela: a linha que ele retirou sai e o
 * encerramento que ele trocou é trocado. A fonte só segue quando o valor que ela fundamenta segue.
 */
export function rebase<Value>(before: Value, now: Value, own: Value, key?: string): Value;
export function rebase(before: unknown, now: unknown, own: unknown, key?: string): unknown {
  if (same(before, now)) return own;
  if (same(own, before)) return now;
  if (isRows(before) && isRows(now) && isRows(own)) return rebaseRows(before, now, own);
  if (Array.isArray(before) && Array.isArray(now) && Array.isArray(own)) {
    return (isSetKey(key) ? rebaseSet : rebaseList)(before, now, own);
  }
  if (!isTree(before) || !isTree(now) || !isTree(own)) return own;
  if (key === 'residual') {
    if (own.kind !== before.kind) return own;
    if (now.kind !== before.kind) return now;
  }
  return isRateKey(key) ? rebaseRate(before, now, own) : rebaseTree(before, now, own);
}

/**
 * Taxa: a herdada inteira segue o base inteira; a própria, em valor ou período, fica inteira,
 * como se o base não a tivesse mudado. O resto da taxa e a fonte seguem a mescla comum.
 */
function rebaseRate(before: Tree, now: Tree, own: Tree): Tree {
  const inherited = same(ratePart(own), ratePart(before));
  return rebaseTree(inherited ? before : { ...before, ...ratePart(now) }, now, own);
}

/** Uma premissa que difere entre duas declarações; ausente de um lado quando só o outro a tem. */
export type PremiseChange = {
  /** Caminho do contrato, com `*` no lugar da linha ou do mês. */
  path: string;
  /** Linha ou mês a que o caminho se refere. */
  item: string | undefined;
  before: unknown;
  after: unknown;
  evidence: boolean;
  /** Período de cada lado, na taxa cujo período difere: sem ele, os valores não se comparam. */
  periods?: { before: unknown; after: unknown };
};

/** Diferença de uma taxa: valor e período numa linha só, na premissa do valor. */
function rateChanges(before: Tree, after: Tree, path: string, item?: string): PremiseChange[] {
  const periods = { before: before.period, after: after.period };
  const rate: PremiseChange[] = same(ratePart(before), ratePart(after))
    ? []
    : [
        {
          path: `${path}/value`,
          item,
          before: before.value,
          after: after.value,
          evidence: false,
          ...(same(periods.before, periods.after) ? {} : { periods }),
        },
      ];
  return [...rate, ...premiseChanges(withoutRatePart(before), withoutRatePart(after), path, item)];
}

/** Premissas em que `after` difere de `before`; fontes e justificativas saem marcadas. */
export function premiseChanges(
  before: unknown,
  after: unknown,
  path = '',
  item?: string,
): PremiseChange[] {
  if (same(before, after)) return [];
  const whole = { path, item, before, after, evidence: false };
  if (isRows(before) && isRows(after)) {
    const [left, right] = [byId(before), byId(after)];
    const changes = [...new Set([...left.keys(), ...right.keys()])].flatMap(id =>
      premiseChanges(left.get(id), right.get(id), `${path}/*`, id),
    );
    // Mesmas linhas em outra ordem: o contrato as compara por posição.
    return changes.length ? changes : [whole];
  }
  if (Array.isArray(before) && Array.isArray(after)) {
    return Array.from({ length: Math.max(before.length, after.length) }).flatMap((_, index) =>
      premiseChanges(before[index], after[index], `${path}/*`, String(index + 1)),
    );
  }
  if (isTree(before) && isTree(after)) {
    return keysOf(before, after).flatMap(key => {
      const next = `${path}/${key}`;
      const [left, right] = [before[key], after[key]];
      if (isRateKey(key) && isTree(left) && isTree(right)) {
        return rateChanges(left, right, next, item);
      }
      if (!isEvidence(key)) return premiseChanges(left, right, next, item);
      return same(left, right)
        ? []
        : [{ path: next, item, before: left, after: right, evidence: true }];
    });
  }
  return [whole];
}

/** Premissa da dimensão a que a mudança pertence; ausente fora das dimensões da família. */
export const dimensionPremise = (
  family: IncomeScenarioFamily,
  change: PremiseChange,
): DimensionPremise | undefined =>
  dimensionPremises[family].find(({ path }) => path === change.path);

/** Decimal canônico de uma premissa numérica; ausente quando ela não é um número legível. */
export function decimalOf(value: unknown): string | undefined {
  const text = typeof value === 'number' ? String(value) : value;
  return typeof text === 'string' && exactDecimalPattern.test(text) ? text : undefined;
}
