import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from '#test';
import type { IncomeScenarioFamily } from '@aimob/contracts';
import protocol from '../../../../protocols/urban-income-scenarios/1.0.0.json';
import { newExpense, newIncomeCapitalization, newRecovery } from './income-capitalization';
import { newIncomeDcf, newResidual } from './income-dcf';
import { newIncomeSchedule } from './income-schedule';
import { newInvolutive, newInvolutiveResidual } from './involutive-premises';
import {
  dimensionPremises,
  evidenceKeys,
  premiseChanges,
  rebase,
  rebasePremises,
} from './scenario-premises';

const capitalization = () => newIncomeCapitalization('2026-11-21');

it('lista as premissas de cada dimensão como o contrato publicado', () => {
  for (const family of Object.keys(dimensionPremises) as IncomeScenarioFamily[]) {
    const listed: Record<string, string[]> = {};
    for (const { dimension, path } of dimensionPremises[family]) {
      (listed[dimension] ??= []).push(path);
    }
    expect(listed as unknown).toEqual(protocol.sensitivities.dimensions[family]);
  }
});

it('conta como fonte as mesmas chaves que o motor', () => {
  const engine = readFileSync(
    join(import.meta.dir, '../../../../crates/aimob-engine/src/financial/income/scenarios.rs'),
    'utf8',
  );
  const listed = /EVIDENCE_KEYS[^=]*= \[([^\]]*)\]/.exec(engine)?.[1]?.match(/\w+/g);
  expect([...evidenceKeys].sort()).toEqual([...(listed ?? [])].sort());
});

it('a linha própria que coincide em identificador com a nova do base recebe outro', () => {
  const blank = capitalization();
  const expense = (id: string, amount: string) => ({ ...newExpense([]), id, amount });
  const withRows = (
    expenses: ReturnType<typeof expense>[],
    recoveries: typeof blank.income.recoveries = [],
  ) => ({ ...blank, income: { ...blank.income, expenses, recoveries } });
  const recovery = { ...newRecovery([], 'despesa-2'), amount: '5' };
  const { income } = rebasePremises(
    withRows([expense('despesa-1', '10')]),
    withRows([expense('despesa-1', '10'), expense('despesa-2', '500')]),
    withRows([expense('despesa-1', '10'), expense('despesa-2', '30')], [recovery]),
  );
  expect(income.expenses.map(item => [item.id, item.amount])).toEqual([
    ['despesa-1', '10'],
    ['despesa-2', '500'],
    ['despesa-2-2', '30'],
  ]);
  expect(income.recoveries.map(item => item.expenseId)).toEqual(['despesa-2-2']);
});

it('o estoque mantido é um conjunto: o que o cenário desmarcou não volta', () => {
  const premises = (retainedProductIds: string[]) => ({
    ...newInvolutive('2026-11-21'),
    residual: {
      ...newInvolutiveResidual('post_horizon_capitalization', 'real'),
      retainedProductIds,
    },
  });
  const merged = rebasePremises(premises(['p1', 'p2']), premises(['p2']), premises(['p1']));
  expect(merged.residual.retainedProductIds).toEqual([]);
});

it('readota o que foi herdado e mantém o que o cenário varia', () => {
  const before = capitalization();
  const own = {
    ...before,
    capitalizationRate: { ...before.capitalizationRate, value: '0.10' },
  };
  const now = {
    ...before,
    monetaryBasis: { ...before.monetaryBasis, regime: 'nominal' as const },
    income: { ...before.income, grossMonthlyRent: '1200' },
    capitalizationRate: { ...before.capitalizationRate, value: '0.09', regime: 'nominal' as const },
  };
  expect(rebase(before, now, own)).toEqual({
    ...now,
    capitalizationRate: { ...now.capitalizationRate, value: '0.10' },
  });
  expect(rebase(before, before, own)).toBe(own);
});

it('a fonte só segue o base quando o valor que ela fundamenta segue', () => {
  const before = capitalization();
  const source = { state: 'declared' as const, statement: 'Contrato vigente.' };
  const now = {
    ...before,
    income: { ...before.income, grossMonthlyRent: '1200', rentSource: source, vacancySource: source },
  };
  const own = { ...before, income: { ...before.income, grossMonthlyRent: '800' } };
  const { income } = rebase(before, now, own);
  expect(income.grossMonthlyRent).toBe('800');
  expect(income.rentSource).toEqual(before.income.rentSource);
  expect(income.vacancySource).toEqual(source);
});

it('linhas seguem pelo identificador: a acrescentada entra, a retirada sai e a própria fica', () => {
  const row = (id: string, amount: string) => ({ ...newExpense([]), id, amount });
  const before = [row('a', '10'), row('b', '20')];
  const now = [row('b', '25'), row('c', '30')];
  const own = [row('a', '11'), row('b', '20'), row('propria', '5')];
  expect(rebase(before, now, own).map(item => [item.id, item.amount])).toEqual([
    ['b', '25'],
    ['c', '30'],
    ['propria', '5'],
  ]);
  // Linha que o cenário retirou não volta.
  expect(rebase(before, now, [row('a', '10')]).map(item => item.id)).toEqual(['c']);
});

it('o horizonte novo do base estende ou corta os fluxos e mantém o mês variado', () => {
  const schedule = (flows: string[]) => ({
    ...newIncomeSchedule('2026-11-21'),
    horizonMonths: flows.length,
    monthlyFlows: flows,
  });
  const before = schedule(['1', '2', '3']);
  const own = schedule(['9', '2', '3']);
  expect(rebase(before, schedule(['1', '2', '3', '4']), own)).toEqual(
    schedule(['9', '2', '3', '4']),
  );
  expect(rebase(before, schedule(['1', '2']), own)).toEqual(schedule(['9', '2']));
  // Horizonte próprio do cenário permanece.
  const longer = schedule(['1', '2', '3', '4', '5']);
  expect(rebase(before, schedule(['7', '2']), longer)).toEqual(schedule(['7', '2', '3', '4', '5']));
});

it('o encerramento que o base troca é trocado no cenário que o herdou', () => {
  const sale = { ...newResidual('sale', 'real'), grossSalePrice: '100' };
  const dcf = (residual: ReturnType<typeof newResidual>) => ({ ...newIncomeDcf('real'), residual });
  const before = dcf(sale as ReturnType<typeof newResidual>);
  const own = dcf({ ...sale, grossSalePrice: '90' } as ReturnType<typeof newResidual>);
  const now = dcf(newResidual('none_justified', 'real'));
  expect(rebase(before, now, own)).toEqual(now);
  expect(rebase(now, before, dcf(newResidual('post_horizon_capitalization', 'real')))).toEqual(
    dcf(newResidual('post_horizon_capitalization', 'real')),
  );
});

it('a diferença separa as fontes e não ignora a ordem das linhas', () => {
  const base = capitalization();
  const changed = {
    ...base,
    income: {
      ...base.income,
      vacancyRate: '0.1',
      vacancySource: { state: 'declared' as const, statement: 'Pesquisa.' },
    },
  };
  expect(premiseChanges(base, changed).map(item => [item.path, item.evidence])).toEqual([
    ['/income/vacancyRate', false],
    ['/income/vacancySource', true],
  ]);
  expect(premiseChanges([{ id: 'a' }, { id: 'b' }], [{ id: 'b' }, { id: 'a' }])).toHaveLength(1);
});

type Rate = { value: string; period: 'monthly' | 'annual' };
/** Onde cada família guarda uma taxa: a declaração e o caminho até ela. */
const rateCases: readonly (readonly [string, object, readonly string[]])[] = [
  [
    'taxa de capitalização',
    { family: 'capitalization', capitalization: capitalization() },
    ['capitalization', 'capitalizationRate'],
  ],
  [
    'taxa de desconto do DCF',
    {
      family: 'dcf',
      schedule: {
        ...newIncomeSchedule('2026-11-21'),
        discountRate: { ...capitalization().capitalizationRate },
      },
      dcf: newIncomeDcf('real'),
    },
    ['schedule', 'discountRate'],
  ],
  [
    'taxa de saída do DCF',
    {
      family: 'dcf',
      schedule: newIncomeSchedule('2026-11-21'),
      dcf: { residual: newResidual('post_horizon_capitalization', 'real') },
    },
    ['dcf', 'residual', 'exitCapitalizationRate'],
  ],
  [
    'taxa de desconto do involutivo',
    { family: 'involutive', involutive: newInvolutive('2026-11-21') },
    ['involutive', 'discountRate'],
  ],
  [
    'taxa de saída do involutivo',
    {
      family: 'involutive',
      involutive: {
        ...newInvolutive('2026-11-21'),
        residual: newInvolutiveResidual('post_horizon_capitalization', 'real'),
      },
    },
    ['involutive', 'residual', 'exitCapitalizationRate'],
  ],
];

type Tree = Record<string, unknown>;
const rateAt = (tree: unknown, path: readonly string[]): Tree =>
  path.reduce<Tree>((node, key) => node[key] as Tree, tree as Tree);
function withRate(tree: object, path: readonly string[], rate: Rate): object {
  const [key, ...rest] = path as [string, ...string[]];
  const node = tree as Tree;
  const next = rest.length
    ? withRate(node[key] as object, rest, rate)
    : { ...(node[key] as Tree), ...rate };
  return { ...node, [key]: next };
}
const declaredRate = (tree: unknown, path: readonly string[]) => {
  const { value, period } = rateAt(tree, path);
  return { value, period };
};

it.each(rateCases)('a %s própria fica inteira, com o período dela', (_, declaration, path) => {
  const at = (value: string, period: Rate['period']) =>
    withRate(declaration, path, { value, period });
  const before = at('0.0065', 'monthly');
  const now = at('0.08', 'annual');
  expect(declaredRate(rebasePremises(before, now, at('0.0080', 'monthly')), path)).toEqual({
    value: '0.0080',
    period: 'monthly',
  });
  // Só o período próprio, com o valor igual ao do base anterior, também é taxa própria.
  expect(declaredRate(rebasePremises(before, now, at('0.0065', 'annual')), path)).toEqual({
    value: '0.0065',
    period: 'annual',
  });
  // A taxa herdada inteira segue o base inteira, mesmo com a fonte própria do cenário ao lado.
  const source = { state: 'declared', statement: 'Fonte própria.' };
  const inherited = withRate(before, path, { ...declaredRate(before, path), source } as Rate);
  const readopted = rebasePremises(before, now, inherited);
  expect(declaredRate(readopted, path)).toEqual({ value: '0.08', period: 'annual' });
  expect(rateAt(readopted, path).source).toEqual(source);
});

it('a diferença da taxa é uma linha só, com o período de cada lado quando ele difere', () => {
  const base = capitalization();
  const own = {
    ...base,
    capitalizationRate: { ...base.capitalizationRate, value: '0.0080', period: 'monthly' as const },
  };
  expect(premiseChanges(base, own)).toEqual([
    {
      path: '/capitalizationRate/value',
      item: undefined,
      before: '0.08',
      after: '0.0080',
      evidence: false,
      periods: { before: 'annual', after: 'monthly' },
    },
  ]);
  const value = { ...base, capitalizationRate: { ...base.capitalizationRate, value: '0.10' } };
  expect(premiseChanges(base, value)).toEqual([
    {
      path: '/capitalizationRate/value',
      item: undefined,
      before: '0.08',
      after: '0.10',
      evidence: false,
    },
  ]);
});
