import { useState } from 'react';
import type { IncomeScenarioPremises, IncomeScenarios } from '@aimob/contracts';
import {
  nextReferences,
  outdatedScenarios,
  pendingReadoptions,
  readopt,
  undoReadoption,
  type Outdated,
  type ScenarioReferences,
} from './scenario-alignment';
import { useRetirements } from './useRetirements';
import type { ScenarioReferenceLog } from './useScenarioReferences';

/** Acompanhamento da família de origem no editor de cenários: marca, readoção e desfazer. */
export function useScenarioAlignment({
  value,
  base,
  references,
  onChange,
}: {
  value: IncomeScenarios | undefined;
  base: IncomeScenarioPremises | undefined;
  references: ScenarioReferenceLog;
  onChange: (value: IncomeScenarios) => void;
}) {
  const [readoptions, recordEmitted] = useRetirements<IncomeScenarios, Outdated>(value);
  // Os editores das famílias guardam texto em edição: premissas trocadas por inteiro os remontam.
  const [replacements, setReplacements] = useState(0);
  const current: ScenarioReferences = value ? references.of(value) : new Map();

  /** Emite os cenários. Sem `base`, a família saiu do caso e as referências ficam como estão. */
  const emit = (
    next: IncomeScenarios,
    { from = current, pending = readoptions }: {
      from?: ScenarioReferences;
      pending?: readonly Outdated[];
    } = {},
  ) => {
    references.record(next, base ? nextReferences(next, base, from) : from);
    recordEmitted(next, pendingReadoptions(next, pending));
    onChange(next);
  };
  const replace = (...change: Parameters<typeof emit>) => {
    setReplacements(count => count + 1);
    emit(...change);
  };
  const withReference = (items: readonly Outdated[], of: (item: Outdated) => IncomeScenarioPremises) =>
    new Map([...current, ...items.map(item => [item.slot, of(item)] as const)]);

  return {
    outdated: value && base ? outdatedScenarios(value, base, current) : [],
    readoptions,
    /** Muda quando as premissas são trocadas por inteiro; serve de `key` aos editores delas. */
    replacements,
    emit,
    replace,
    readopt: (items: readonly Outdated[]) => {
      if (!value || !base) return;
      replace(readopt(value, items), {
        from: withReference(items, () => base),
        pending: [...readoptions, ...items],
      });
    },
    undo: (item: Outdated) => {
      if (!value) return;
      replace(undoReadoption(value, item), {
        from: withReference([item], ({ reference }) => reference),
        pending: readoptions.filter(other => other !== item),
      });
    },
  };
}
