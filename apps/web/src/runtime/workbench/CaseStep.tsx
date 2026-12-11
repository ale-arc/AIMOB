import type { StepProps } from './shared/step-props';

/** Etapa Caso: escopo da avaliação e justificativa da revisão em edição. */
export function CaseStep({
  document,
  canEdit,
  change,
  reason,
  onReasonChange,
}: Pick<StepProps, 'document' | 'canEdit' | 'change'> & {
  reason: string;
  onReasonChange: (reason: string) => void;
}) {
  return (
    <section className="runtime-card">
      <h2>Escopo da avaliação</h2>
      <div className="runtime-form-grid">
        {(['title', 'purpose', 'objective', 'baseDate'] as const).map((key, index) => (
          <label key={key}>
            {['Título', 'Finalidade', 'Objetivo', 'Data-base'][index]}
            <input
              id={key === 'title' ? 'journey-case-title' : undefined}
              disabled={!canEdit}
              type={key === 'baseDate' ? 'date' : 'text'}
              value={document[key]}
              onChange={e => change({ [key]: e.target.value })}
            />
          </label>
        ))}
      </div>
      <label>
        Justificativa da revisão
        <textarea
          disabled={!canEdit}
          value={reason}
          onChange={e => onReasonChange(e.target.value)}
        />
      </label>
    </section>
  );
}
