/**
 * Cenários e sensibilidades que a família de origem deixou para trás: quais são, o que herdaram
 * dela e como readotam o base.
 */
import type {
  IncomeScenarioPremises,
  IncomeScenarios,
  RuntimeDocument,
} from '@aimob/contracts';
import { declaredPremises } from './income-scenarios';
import { rebase, same } from './scenario-premises';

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
    const readopted = rebase(reference, base, current);
    return same(readopted, current) ? [] : [{ slot, reference, current, readopted }];
  });
}

/** Referências depois de uma edição: quem está em dia passa a acompanhar a família atual. */
export function nextReferences(
  value: IncomeScenarios,
  base: IncomeScenarioPremises,
  references: ScenarioReferences,
): ScenarioReferences {
  const behind = new Map(
    outdatedScenarios(value, base, references).map(item => [item.slot, item.reference]),
  );
  return new Map(slotPremises(value).map(([slot]) => [slot, behind.get(slot) ?? base]));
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
