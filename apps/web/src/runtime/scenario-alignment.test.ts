import { expect, it } from '#test';
import type { IncomeScenarioPremises, IncomeScenarios, RuntimeDocument } from '@aimob/contracts';
import { newDocument } from './document';
import { newExpense, newIncomeCapitalization, newRecovery } from './income-capitalization';
import { newIncomeScenarios } from './income-scenarios';
import { newInvolutive, newSale } from './involutive-premises';
import { nextReferences, outdatedScenarios, type ScenarioReferences } from './scenario-alignment';

type Capitalization = Extract<IncomeScenarioPremises, { family: 'capitalization' }>;

const blank = newIncomeCapitalization('2026-11-21');
const capitalization = (
  rate: string,
  income: Partial<typeof blank.income> = {},
): Capitalization => ({
  family: 'capitalization',
  capitalization: {
    ...blank,
    income: { ...blank.income, ...income },
    capitalizationRate: { ...blank.capitalizationRate, value: rate },
  },
});

function scenarios(adverse: IncomeScenarioPremises): IncomeScenarios {
  const document = {
    ...newDocument(true),
    incomeCapitalization: blank,
    involutive: newInvolutive('2026-11-21'),
  } as RuntimeDocument;
  const value = newIncomeScenarios(document, adverse.family)!;
  return { ...value, adverse: { ...value.adverse, premises: adverse } };
}

const adverseOf = (
  own: IncomeScenarioPremises,
  before: IncomeScenarioPremises,
  now: IncomeScenarioPremises,
) => {
  const references: ScenarioReferences = new Map([['adverse', before]]);
  return outdatedScenarios(scenarios(own), now, references)[0]?.readopted;
};

it('a recuperação própria sai com a despesa que o base retirou', () => {
  const expense = newExpense([]);
  const recovery = newRecovery([], expense.id);
  const readopted = adverseOf(
    capitalization('0.08', { expenses: [expense], recoveries: [recovery] }),
    capitalization('0.08', { expenses: [expense] }),
    capitalization('0.08'),
  ) as Capitalization;
  expect(readopted.capitalization.income.expenses).toEqual([]);
  expect(readopted.capitalization.income.recoveries).toEqual([]);
});

it('a venda própria sai quando o base encurta o horizonte, e a que já sobrava fica', () => {
  const origin = { ...newInvolutive('2026-11-21'), horizonMonths: 24 };
  const sale = (id: string, month: number) => ({
    ...newSale([], origin.project.products[0]?.id ?? 'produto-1'),
    id,
    month,
  });
  const withProduct = {
    ...origin,
    project: {
      ...origin.project,
      products: origin.project.products.length
        ? origin.project.products
        : [
            {
              id: 'produto-1',
              designation: 'Produto',
              unit: 'un' as const,
              totalQuantity: '1',
              unitPrice: '0',
              source: { state: 'pending' as const, statement: '' },
            },
          ],
    },
    sales: [],
  };
  const readopted = adverseOf(
    { family: 'involutive', involutive: { ...withProduct, sales: [sale('a', 6), sale('b', 20), sale('c', 30)] } },
    { family: 'involutive', involutive: withProduct },
    { family: 'involutive', involutive: { ...withProduct, horizonMonths: 12 } },
  );
  const sales = readopted?.family === 'involutive' ? readopted.involutive.sales : [];
  expect(sales.map(item => item.id)).toEqual(['a', 'c']);
});

it('a variação própria que coincide com o base por um momento não vira herança', () => {
  const value = scenarios(capitalization('0.10'));
  const start: ScenarioReferences = new Map([['adverse', capitalization('0.08')]]);
  const coinciding = capitalization('0.10', { grossMonthlyRent: '5' });
  const references = nextReferences(value, coinciding, start);
  const now = capitalization('0.11');
  const behind = outdatedScenarios(value, now, references).map(item => item.slot);
  expect(behind).not.toContain('adverse');
});
