import { useMutation } from '@tanstack/react-query';
import type { ExportReportResult } from '../client';

/** Exporta um laudo DOCX da revisão confirmada; cancelar a gravação não é falha. */
export function DocxExport({
  label,
  exported,
  run,
}: {
  label: string;
  exported: string;
  run: () => Promise<ExportReportResult>;
}) {
  const mutation = useMutation({ mutationFn: run });
  return (
    <>
      <button type="button" disabled={mutation.isPending} onClick={() => mutation.mutate()}>
        {label}
      </button>
      {mutation.data?.exported && (
        <p>
          {exported} para {mutation.data.path}.
        </p>
      )}
      {mutation.error && <p role="alert">{mutation.error.message}</p>}
    </>
  );
}
