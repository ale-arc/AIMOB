import { RecordInput } from './shared/RecordInput';
import type { StepProps } from './shared/step-props';

/** Etapa Avaliandos: identidade e atributos de cada imóvel avaliando. */
export function SubjectsStep({
  document,
  canEdit,
  change,
}: Pick<StepProps, 'document' | 'canEdit' | 'change'>) {
  return (
    <section className="runtime-card">
      <h2>Imóveis avaliandos</h2>
      <p>Cada projeção e decisão permanece vinculada à identidade do seu avaliando.</p>
      {document.subjects.map((subject, index) => (
        <div className="runtime-subject" key={subject.id}>
          <label>
            Designação
            <input
              disabled={!canEdit}
              value={subject.designation}
              onChange={e => {
                const subjects = [...document.subjects];
                subjects[index] = { ...subject, designation: e.target.value };
                change({ subjects });
              }}
            />
          </label>
          <div className="runtime-form-grid">
            {document.variables
              .filter(variable => !variable.derivation)
              .map(variable => (
                <label key={variable.key}>
                  {variable.label} {variable.unit && `(${variable.unit})`}
                  <RecordInput
                    record={subject}
                    variable={variable}
                    disabled={!canEdit}
                    label={`${subject.designation} ${variable.label}`}
                    onChange={next => {
                      const subjects = [...document.subjects];
                      subjects[index] = next;
                      change({ subjects });
                    }}
                  />
                </label>
              ))}
          </div>
          <small>{subject.id}</small>
        </div>
      ))}
      <button
        id="journey-add-subject"
        disabled={!canEdit}
        onClick={() =>
          change({
            subjects: [
              ...document.subjects,
              {
                id: crypto.randomUUID(),
                designation: `Avaliando ${document.subjects.length + 1}`,
                values: {},
              },
            ],
          })
        }
      >
        Adicionar avaliando
      </button>
    </section>
  );
}
