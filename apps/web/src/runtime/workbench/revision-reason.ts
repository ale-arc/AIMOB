import type { JourneyStep } from '../journey';

/** Motivo da próxima revisão enquanto ela é redigida. */
export type ReasonDraft = {
  /** Texto do avaliador, inclusive vazio; nulo enquanto vale a sugestão. */
  written: string | null;
  /** Registro da escolha em busca parcial, que acompanha a sugestão; vazio quando não há. */
  searchNote: string;
  /** A edição restaura uma revisão anterior, ato que exige justificativa profissional. */
  restoring: boolean;
};

export const unwrittenReason: ReasonDraft = { written: null, searchNote: '', restoring: false };

/**
 * Motivo sugerido a partir das etapas alteradas sobre a revisão base; vazio sem alteração. Com
 * qualquer etapa, o texto cumpre a régua do núcleo (10 a 4000 caracteres não brancos).
 */
export function suggestedRevisionReason(changed: readonly JourneyStep[]): string {
  if (changed.length === 0) return '';
  return `Alterou: ${changed.map(step => step.toLocaleLowerCase('pt-BR')).join(', ')}.`;
}

/** Texto do campo: o do avaliador ou, enquanto ele não escreve, a sugestão. */
export function revisionReasonText(draft: ReasonDraft, changed: readonly JourneyStep[]): string {
  if (draft.written !== null) return draft.written;
  return [suggestedRevisionReason(changed), draft.searchNote].filter(Boolean).join(' ');
}

/** Junta a escolha em busca parcial ao motivo, sem apagar o que o avaliador já escreveu. */
export function withSearchNote(draft: ReasonDraft, note: string): ReasonDraft {
  return draft.written?.trim()
    ? { ...draft, written: `${draft.written}\n${note}` }
    : { ...draft, written: null, searchNote: note };
}

/**
 * Motivo ao preparar uma restauração: vazio, para o avaliador justificar. A justificativa já
 * escrita permanece quando ele troca a revisão a restaurar.
 */
export function restorationReason(draft: ReasonDraft): ReasonDraft {
  return { ...unwrittenReason, written: draft.restoring ? draft.written : '', restoring: true };
}

/** Motivo quando a edição volta à revisão base: só o texto do avaliador permanece. */
export function reasonWithoutChanges(draft: ReasonDraft): ReasonDraft {
  return draft.written?.trim() ? { ...unwrittenReason, written: draft.written } : unwrittenReason;
}
