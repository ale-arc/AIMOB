import { useState } from 'react';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import { applyPatch, type DocumentPatch } from '../document';
import type { RemovableField } from './shared/step-props';

export const defaultRevisionReason = 'Atualização dos dados da avaliação.';

/** Rascunho do documento sobre a revisão confirmada, com a justificativa da próxima revisão. */
export function useDocumentDraft(appraisal: RuntimeAppraisal) {
  const [document, setDocument] = useState<RuntimeDocument>(appraisal.document);
  const [reason, setReason] = useState(defaultRevisionReason);
  const [selectionPending, setSelectionPending] = useState(false);
  // Nova revisão confirmada: a edição parte dela, e etapa, avaliando e execução permanecem.
  const [syncedRevision, setSyncedRevision] = useState(appraisal.revision);
  if (syncedRevision !== appraisal.revision) {
    setSyncedRevision(appraisal.revision);
    setDocument(appraisal.document);
    setReason(defaultRevisionReason);
    setSelectionPending(false);
  }

  const dirty =
    selectionPending || JSON.stringify(document) !== JSON.stringify(appraisal.document);

  function change(patch: DocumentPatch, remove?: RemovableField) {
    setDocument(previous => {
      const next = applyPatch(previous, patch);
      if (remove) delete next[remove];
      return next;
    });
  }

  return {
    document,
    setDocument,
    reason,
    setReason,
    selectionPending,
    setSelectionPending,
    dirty,
    change,
  };
}
