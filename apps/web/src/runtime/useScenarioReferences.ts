import { useState } from 'react';
import type { IncomeScenarios, RuntimeDocument } from '@aimob/contracts';
import { confirmedReferences, type ScenarioReferences } from './scenario-alignment';

/**
 * Família de origem com que cada cenário do rascunho estava em dia. O registro vale só para os
 * cenários que o editor emitiu; trocados por fora (revisão confirmada, descarte ou recuperação),
 * vale a família da revisão confirmada. Mora na bancada para sobreviver à troca de etapa.
 */
export function useScenarioReferences(confirmed: RuntimeDocument) {
  const [last, setLast] = useState<{ value: IncomeScenarios; references: ScenarioReferences }>();
  return {
    of: (value: IncomeScenarios): ScenarioReferences =>
      last?.value === value ? last.references : confirmedReferences(confirmed, value),
    record: (value: IncomeScenarios, references: ScenarioReferences) =>
      setLast({ value, references }),
  };
}

export type ScenarioReferenceLog = ReturnType<typeof useScenarioReferences>;
