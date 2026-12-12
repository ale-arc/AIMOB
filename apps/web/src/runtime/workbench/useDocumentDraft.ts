import { useState } from 'react';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import { applyPatch, type DocumentPatch } from '../document';
import { changedSteps } from '../journey';
import { suggestedRevisionReason, unwrittenReason, type ReasonDraft } from './revision-reason';
import type { RemovableField } from './shared/step-props';

/** Rascunho do documento sobre a revisão confirmada, com o motivo da próxima revisão. */
export function useDocumentDraft(appraisal: RuntimeAppraisal) {
  const [document, setDocument] = useState<RuntimeDocument>(appraisal.document);
  const [reasonDraft, setReasonDraft] = useState<ReasonDraft>(unwrittenReason);
  const [selectionPending, setSelectionPending] = useState(false);
  // Nova revisão confirmada: a edição parte dela, e etapa, avaliando e execução permanecem.
  const [syncedRevision, setSyncedRevision] = useState(appraisal.revision);
  if (syncedRevision !== appraisal.revision) {
    setSyncedRevision(appraisal.revision);
    setDocument(appraisal.document);
    setReasonDraft(unwrittenReason);
    setSelectionPending(false);
  }

  // Edição e sugestão leem a mesma comparação: não há confirmação sem seção a nomear.
  const changed = changedSteps(appraisal.document, document);
  const dirty = selectionPending || changed.length > 0;
  // Enquanto o avaliador não escreve, o motivo acompanha as seções alteradas.
  const reason = reasonDraft.written ?? suggestedRevisionReason(changed);

  function writeReason(written: string) {
    setReasonDraft(previous => ({ ...previous, written }));
  }

  function change(patch: DocumentPatch, remove?: RemovableField) {
    setDocument(previous => {
      const next = applyPatch(previous, patch);
      if (remove) delete next[remove];
      return next;
    });
  }

  /** Prepara uma revisão anterior: a justificativa profissional é do avaliador, sem sugestão. */
  function restore(previous: RuntimeDocument) {
    setDocument(structuredClone(previous));
    setReasonDraft(
      changedSteps(appraisal.document, previous).length > 0
        ? { written: '', restoring: true }
        : unwrittenReason,
    );
  }

  /** Registra no motivo a escolha feita em busca parcial, depois do que o avaliador já escreveu. */
  function choosePartialSearch(note: string) {
    setReasonDraft(previous => ({
      ...previous,
      written: previous.written?.trim() ? `${previous.written}\n${note}` : note,
    }));
    setSelectionPending(true);
  }

  return {
    document,
    setDocument,
    reason,
    reasonDraft,
    setReasonDraft,
    writeReason,
    selectionPending,
    setSelectionPending,
    dirty,
    change,
    restore,
    choosePartialSearch,
  };
}
