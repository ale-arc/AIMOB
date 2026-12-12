/**
 * Cenários e sensibilidades que a família de origem deixou para trás: quais são, o que herdaram
 * dela e como readotam o base.
 */
import type {
  IncomeScenarioPremises,
  IncomeScenarios,
  RuntimeDocument,
} from '@aimob/contracts';
import { admitsRecovery } from './income-capitalization';
import { declaredPremises } from './income-scenarios';
import { outsideHorizon } from './involutive-draft';
import { rebasePremises, same } from './scenario-premises';

/** Quem traz premissas próprias: uma alternativa ou uma sensibilidade, pelo identificador. */
export type ScenarioSlot = 'adverse' | 'favorable' | `sensitivity:${string}`;

/** Família de origem com que as premissas de cada cenário estavam em dia. */
export type ScenarioReferences = ReadonlyMap<ScenarioSlot, IncomeScenarioPremises>;

export const sensitivitySlot = (id: string): ScenarioSlot => `sensitivity:${id}`;

export const slotLabel = (slot: ScenarioSlot): string => {
  if (slot === 'adverse') return 'cenário adverso';
  if (slot === 'favorable') return 'cenário favorável';
  return `sensibilidade ${slot.slice('sensitivity:'.length)}`;
};

const slotPremises = (
  value: IncomeScenarios,
): readonly (readonly [ScenarioSlot, IncomeScenarioPremises])[] => [
  ['adverse', value.adverse.premises],
  ['favorable', value.favorable.premises],
  ...value.sensitivities.map(item => [sensitivitySlot(item.id), item.premises] as const),
];

function withPremises(
  value: IncomeScenarios,
  slot: ScenarioSlot,
  premises: IncomeScenarioPremises,
): IncomeScenarios {
  if (slot === 'adverse' || slot === 'favorable') {
    return { ...value, [slot]: { ...value[slot], premises } };
  }
  return {
    ...value,
    sensitivities: value.sensitivities.map(item =>
      sensitivitySlot(item.id) === slot ? { ...item, premises } : item,
    ),
  };
}

/** Referências da revisão confirmada: os cenários dela foram conferidos contra a família dela. */
export function confirmedReferences(
  confirmed: RuntimeDocument,
  value: IncomeScenarios,
): ScenarioReferences {
  const base = confirmed.incomeScenarios && declaredPremises(confirmed, value.family);
  return new Map(base ? slotPremises(value).map(([slot]) => [slot, base]) : []);
}

type Income = Extract<
  IncomeScenarioPremises,
  { family: 'capitalization' }
>['capitalization']['income'];
type Project = Extract<IncomeScenarioPremises, { family: 'involutive' }>['involutive'];

const recoverable = ({ expenses }: Income, id: string) =>
  expenses.some(expense => expense.id === id && admitsRecovery(expense));
const has = (rows: readonly { id: string }[], id: string) => rows.some(row => row.id === id);

/**
 * Retira das premissas readotadas o que a própria readoção deixou sem apoio: a linha do cenário
 * que citava outra retirada pelo base, ou que ficou fora do horizonte dele. O que já estava sem
 * apoio no cenário continua lá, para o editor e o núcleo apontarem.
 */
function withoutOrphans(
  next: IncomeScenarioPremises,
  own: IncomeScenarioPremises,
): IncomeScenarioPremises {
  if (next.family === 'capitalization' && own.family === 'capitalization') {
    const [after, before] = [next.capitalization.income, own.capitalization.income];
    const recoveries = after.recoveries.filter(
      ({ expenseId }) => recoverable(after, expenseId) || !recoverable(before, expenseId),
    );
    return {
      ...next,
      capitalization: { ...next.capitalization, income: { ...after, recoveries } },
    };
  }
  if (next.family !== 'involutive' || own.family !== 'involutive') return next;
  const [after, before] = [next.involutive, own.involutive];
  const supported = (holds: (value: Project) => boolean) => holds(after) || !holds(before);
  const inTime = ({ month }: { month: number }) =>
    supported(value => !outsideHorizon(month, value.horizonMonths));
  const { residual } = after;
  return {
    ...next,
    involutive: {
      ...after,
      sales: after.sales.filter(
        sale => inTime(sale) && supported(({ project }) => has(project.products, sale.productId)),
      ),
      payments: after.payments.filter(
        payment =>
          inTime(payment) && supported(({ project }) => has(project.budgets, payment.budgetId)),
      ),
      acquisitionCharges: after.acquisitionCharges.filter(inTime),
      residual:
        residual.kind === 'post_horizon_capitalization'
          ? {
              ...residual,
              retainedProductIds: residual.retainedProductIds.filter(id =>
                supported(({ project }) => has(project.products, id)),
              ),
            }
          : residual,
    },
  };
}

/** Cenário desatualizado: o que ele traz, o que traria ao readotar o base e a referência perdida. */
export type Outdated = {
  slot: ScenarioSlot;
  reference: IncomeScenarioPremises;
  current: IncomeScenarioPremises;
  readopted: IncomeScenarioPremises;
};

/** Cenários que ainda trazem premissa herdada que a família de origem já mudou. */
export function outdatedScenarios(
  value: IncomeScenarios,
  base: IncomeScenarioPremises,
  references: ScenarioReferences,
): readonly Outdated[] {
  return slotPremises(value).flatMap(([slot, current]) => {
    const reference = references.get(slot);
    if (!reference) return [];
    const readopted = withoutOrphans(rebasePremises(reference, base, current), current);
    return same(readopted, current) ? [] : [{ slot, reference, current, readopted }];
  });
}

/**
 * Referências depois de uma edição. Só quem parte do base passa à família atual: a edição campo a
 * campo mantém a referência, senão um valor próprio igual ao do base viraria herança.
 */
export function nextReferences(
  value: IncomeScenarios,
  base: IncomeScenarioPremises,
  references: ScenarioReferences,
): ScenarioReferences {
  return new Map(
    slotPremises(value).map(([slot, premises]) => [
      slot,
      same(premises, base) ? base : (references.get(slot) ?? base),
    ]),
  );
}

export const readopt = (value: IncomeScenarios, items: readonly Outdated[]): IncomeScenarios =>
  items.reduce((next, item) => withPremises(next, item.slot, item.readopted), value);

export const undoReadoption = (value: IncomeScenarios, item: Outdated): IncomeScenarios =>
  withPremises(value, item.slot, item.current);

/** Readoções que ainda se podem desfazer: as premissas do cenário não foram editadas depois. */
export function pendingReadoptions(
  value: IncomeScenarios,
  readoptions: readonly Outdated[],
): readonly Outdated[] {
  const premises = new Map(slotPremises(value));
  return readoptions.filter(item => premises.get(item.slot) === item.readopted);
}
