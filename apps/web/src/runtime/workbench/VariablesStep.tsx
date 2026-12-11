import { VariablesPanel } from '../VariablesPanel';
import type { StepProps } from './shared/step-props';

/** Etapa Variáveis: cadastro das variáveis do modelo. */
export function VariablesStep({
  document,
  canEdit,
  change,
}: Pick<StepProps, 'document' | 'canEdit' | 'change'>) {
  return (
    <VariablesPanel document={document} disabled={!canEdit} onChange={patch => change(patch)} />
  );
}
