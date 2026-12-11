import type { RuntimeAppraisal } from '@aimob/contracts';

/** Cabeçalho da bancada: revisão, estado do rascunho e confirmação das alterações. */
export function WorkbenchHeading({
  appraisal,
  title,
  dirty,
  canEdit,
  pending,
  onConfirm,
}: {
  appraisal: RuntimeAppraisal;
  title: string;
  dirty: boolean;
  canEdit: boolean;
  pending: boolean;
  onConfirm: () => void;
}) {
  return (
    <div className="runtime-workbench-heading">
      <div>
        <p className="runtime-kicker">AVALIAÇÃO · REVISÃO {appraisal.revision}</p>
        <h1>{title}</h1>
        <small>
          {dirty ? 'Alterações ainda não confirmadas' : 'Rascunho confirmado'} ·{' '}
          {appraisal.documentHash.slice(0, 12)}
        </small>
      </div>
      <button
        id="journey-confirm"
        className="primary"
        disabled={!dirty || !canEdit || pending}
        onClick={onConfirm}
      >
        {pending ? 'Processando…' : 'Confirmar alterações'}
      </button>
    </div>
  );
}
