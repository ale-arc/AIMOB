import { fileToUploadEvidenceInput } from '../api';
import { DossierEditor } from '../DossierEditor';
import type { StepProps } from './shared/step-props';

/** Etapa Dossiê: textos do laudo e evidências da revisão. */
export function DossierStep({
  client,
  appraisal,
  document,
  canEdit,
  pending,
  change,
}: Pick<StepProps, 'client' | 'appraisal' | 'document' | 'canEdit' | 'pending' | 'change'>) {
  return (
    <DossierEditor
      document={document}
      revision={appraisal.revision}
      editable={canEdit && !pending}
      savedEvidenceIds={(appraisal.document.evidence ?? []).map(e => e.id)}
      onChange={change}
      onUpload={async (subjects, origin, file) =>
        client.uploadEvidence(
          await fileToUploadEvidenceInput(
            appraisal.id,
            appraisal.revision,
            subjects,
            origin,
            file,
          ),
        )
      }
      onDownload={async (evidence, subject) => {
        await client.openEvidence(appraisal.id, appraisal.revision, subject, evidence.id);
      }}
    />
  );
}
