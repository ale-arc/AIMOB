import { useState } from 'react';

/**
 * Retiradas em cascata que o editor ainda pode desfazer. Elas valem só para o rascunho que ele
 * emitiu: trocado por fora, caducam. Devolve as retiradas e o registro de cada rascunho emitido.
 */
export function useRetirements<Value extends object, Retired>(value: Value | undefined) {
  const [last, setLast] = useState<{ value: Value; retirements: readonly Retired[] }>();
  const retirements = last && last.value === value ? last.retirements : [];
  const recordEmitted = (next: Value, pending: readonly Retired[]) =>
    setLast({ value: next, retirements: pending });
  return [retirements, recordEmitted] as const;
}
