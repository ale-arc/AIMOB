import { expect, it } from '#test';
import type { IncomeScenarioFamily } from '@aimob/contracts';
import protocol from '../../../../protocols/urban-income-scenarios/1.0.0.json';
import { newExpense, newIncomeCapitalization } from './income-capitalization';
import { newIncomeDcf, newResidual } from './income-dcf';
import { newIncomeSchedule } from './income-schedule';
import { dimensionPremises, premiseChanges, rebase } from './scenario-premises';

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
