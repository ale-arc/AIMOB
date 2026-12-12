import { useState } from 'react';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import { applyPatch, type DocumentPatch } from '../document';
import { changedSteps } from '../journey';
import {
  reasonWithoutChanges,
  restorationReason,
  revisionReasonText,
  unwrittenReason,
  withSearchNote,
  type ReasonDraft,
} from './revision-reason';
import type { RemovableField } from './shared/step-props';

/** Rascunho do documento sobre a revisão confirmada, com o motivo da próxima revisão. */
export function useDocumentDraft(appraisal: RuntimeAppraisal) {
  const [document, setDocument] = useState<RuntimeDocument>(appraisal.document);
  const [reasonDraft, setReasonDraft] = useState<ReasonDraft>(unwrittenReason);
  const [selectionPending, setSelectionPending] = useState(false);

  /** Volta a edição à revisão confirmada. */
  function reset() {
    setDocument(appraisal.document);
    setReasonDraft(unwrittenReason);
    setSelectionPending(false);
  }

  // Nova revisão confirmada: a edição parte dela, e etapa, avaliando e execução permanecem.
  const [syncedRevision, setSyncedRevision] = useState(appraisal.revision);
  if (syncedRevision !== appraisal.revision) {
    setSyncedRevision(appraisal.revision);
    reset();
  }

  // O indicador de edição e a sugestão do motivo leem a mesma comparação.
  const changed = changedSteps(appraisal.document, document);
  const dirty = selectionPending || changed.length > 0;

  // Desfeita a edição, a restauração preparada e o campo esvaziado deixam de valer.
  const [wasDirty, setWasDirty] = useState(dirty);
  if (wasDirty !== dirty) {
    setWasDirty(dirty);
    if (!dirty) setReasonDraft(reasonWithoutChanges);
  }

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

  /** Retoma um rascunho de recuperação. */
  function resume(recovered: { document: RuntimeDocument; revisionReason: ReasonDraft }) {
    setDocument(recovered.document);
    setReasonDraft(recovered.revisionReason);
  }

  /** Prepara uma revisão anterior como edição; a vigente já é a base e nada restaura. */
  function restore(previous: RuntimeDocument) {
    setDocument(structuredClone(previous));
    if (changedSteps(appraisal.document, previous).length > 0) setReasonDraft(restorationReason);
  }

  function choosePartialSearch(note: string) {
    setReasonDraft(previous => withSearchNote(previous, note));
    setSelectionPending(true);
  }

  return {
    document,
    setDocument,
    reason: revisionReasonText(reasonDraft, changed),
    reasonDraft,
    writeReason,
    selectionPending,
    setSelectionPending,
    dirty,
    change,
    reset,
    resume,
    restore,
    choosePartialSearch,
  };
}
