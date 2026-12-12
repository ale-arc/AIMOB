import type { JourneyStep } from '../journey';

/** Motivo da próxima revisão enquanto ela é redigida. */
export type ReasonDraft = {
  /** Texto do avaliador, inclusive vazio; nulo enquanto vale a sugestão. */
  written: string | null;
  /** A edição restaura uma revisão anterior, ato que exige justificativa profissional. */
  restoring: boolean;
};

export const unwrittenReason: ReasonDraft = { written: null, restoring: false };

/**
 * Motivo sugerido a partir das etapas alteradas sobre a revisão base; vazio sem alteração. Com
 * qualquer etapa, o texto cumpre a régua do núcleo (10 a 4000 caracteres não brancos).
 */
export function suggestedRevisionReason(changed: readonly JourneyStep[]): string {
  if (changed.length === 0) return '';
  return `Alterou: ${changed.map(step => step.toLocaleLowerCase('pt-BR')).join(', ')}.`;
}
