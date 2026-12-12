import { useState } from 'react';
import { ElementIdentification } from '../ElementIdentification';
import { ExclusionDialog } from '../ExclusionDialog';
import { SampleImport } from '../SampleImport';
import { applyDecisions, type ElementDecision } from '../sanitation';
import { RecordInput } from './shared/RecordInput';
import type { StepProps } from './shared/step-props';

/** Etapa Amostra: importação, proveniência e exclusão ou restauração de elementos. */
export function SampleStep({
  client,
  appraisal,
  document,
  canEdit,
  dirty,
  pending,
  change,
  setDocument,
  onSaved,
  whilePending,
}: Pick<
  StepProps,
  | 'client'
  | 'appraisal'
  | 'document'
  | 'canEdit'
  | 'dirty'
  | 'pending'
  | 'change'
  | 'setDocument'
  | 'onSaved'
> & {
  /** Marca a bancada como ocupada durante a ação, sem capturar a falha. */
  whilePending: (action: () => Promise<void>) => Promise<void>;
}) {
  const [sampleDecision, setSampleDecision] = useState<{
    mode: 'exclude' | 'restore';
    decision: ElementDecision;
  } | null>(null);

  // Colunas derivadas (codificação binária, interações) saem do núcleo e não são digitadas.
  const sampleColumns = [document.dependent, ...document.variables.filter(v => !v.derivation)];

  return (
    <section className="runtime-card">
      <h2>Amostra de mercado</h2>
      <p>
        {document.sample.filter(row => !row.excluded).length} elementos ativos ·{' '}
        {document.sample.length} preservados
      </p>
      {dirty && (
        <p className="runtime-notice">
          Confirme as alterações locais antes de preparar uma importação.
        </p>
      )}
      <SampleImport
        key={`${appraisal.id}:${appraisal.revision}`}
        document={document}
        editable={canEdit && !dirty}
        onReadWorkbook={bytes => client.readWorkbook(bytes)}
        onFindMapping={headers => client.findImportMapping(headers)}
        onForgetMapping={signature => client.deleteImportMapping(signature)}
        onPrepare={(input, decisions, justification) =>
          client.previewSampleImport(
            appraisal.id,
            appraisal.revision,
            input,
            decisions,
            justification,
          )
        }
        onConfirm={(input, previewHash, decisions, justification) =>
          whilePending(async () => {
            const next = await client.confirmSampleImport(
              appraisal.id,
              appraisal.revision,
              input,
              previewHash,
              decisions,
              justification,
            );
            setDocument(next.document);
            onSaved(next);
          })
        }
      />
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Elemento</th>
              {sampleColumns.map(v => (
                <th scope="col" key={v.key}>{v.label}</th>
              ))}
              <th scope="col">Fonte e coleta</th>
              <th scope="col">Estado</th>
            </tr>
          </thead>
          <tbody>
            {document.sample.map((row, index) => (
              <tr key={row.id} className={row.excluded ? 'excluded' : ''}>
                <th scope="row" className="runtime-row-header">{row.id}</th>
                {sampleColumns.map(v => (
                  <td key={v.key}>
                    <RecordInput
                      record={row}
                      variable={v}
                      disabled={!canEdit}
                      label={`${row.id} ${v.label}`}
                      onChange={next => {
                        const sample = [...document.sample];
                        sample[index] = next;
                        change({ sample });
                      }}
                    />
                  </td>
                ))}
                <td>
                  <label>
                    Fonte
                    <input
                      disabled={!canEdit}
                      value={row.source}
                      onChange={e => {
                        const sample = [...document.sample];
                        sample[index] = { ...row, source: e.target.value };
                        change({ sample });
                      }}
                    />
                  </label>
                  <label>
                    Data de coleta
                    <input
                      type="date"
                      disabled={!canEdit}
                      value={row.collectedAt ?? ''}
                      onChange={e => {
                        const sample = [...document.sample];
                        const next = { ...row };
                        if (e.target.value) next.collectedAt = e.target.value;
                        else delete next.collectedAt;
                        sample[index] = next;
                        change({ sample });
                      }}
                    />
                  </label>
                  <label>
                    Natureza do dado
                    <select
                      disabled={!canEdit}
                      value={row.dataNature ?? ''}
                      onChange={e => {
                        const sample = [...document.sample];
                        const next = { ...row };
                        if (e.target.value) {
                          next.dataNature = e.target.value as NonNullable<
                            typeof row.dataNature
                          >;
                        } else {
                          delete next.dataNature;
                        }
                        sample[index] = next;
                        change({ sample });
                      }}
                    >
                      <option value="">Não informada (pendência)</option>
                      <option value="offer">Oferta</option>
                      <option value="transaction">Transação</option>
                      <option value="assessment">Avaliação declarada</option>
                      <option value="other">Outra natureza declarada</option>
                    </select>
                  </label>
                  {(!row.source || !row.collectedAt || !row.dataNature) && (
                    <small>Pendência de proveniência</small>
                  )}
                  <ElementIdentification
                    row={row}
                    evidenceFiles={document.evidence ?? []}
                    disabled={!canEdit}
                    onChange={next => {
                      const sample = [...document.sample];
                      sample[index] = next;
                      change({ sample });
                    }}
                  />
                </td>
                <td>
                  <button
                    disabled={!canEdit}
                    onClick={() =>
                      setSampleDecision({
                        mode: row.excluded ? 'restore' : 'exclude',
                        decision: { elementId: row.id, justification: '' },
                      })
                    }
                  >
                    {row.excluded ? 'Restaurar' : 'Excluir do modelo'}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <button
        disabled={!canEdit}
        onClick={() =>
          change({
            sample: [
              ...document.sample,
              {
                id: `E-${document.sample.length + 1}`,
                values: {},
                excluded: false,
                justification: '',
                source: '',
              },
            ],
          })
        }
      >
        Adicionar elemento
      </button>
      {sampleDecision && (
        <ExclusionDialog
          mode={sampleDecision.mode}
          decisions={[sampleDecision.decision]}
          busy={pending}
          onCancel={() => setSampleDecision(null)}
          onConfirm={decisions => {
            setDocument(previous =>
              applyDecisions(previous, decisions, sampleDecision.mode === 'exclude'),
            );
            setSampleDecision(null);
          }}
        />
      )}
    </section>
  );
}
