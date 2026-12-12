import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type {
  FactorMeanIntervalResult,
  RuntimeDocument,
  RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';
import {
  factorItemLabels,
  factorPlanQuery,
  factorRequirementLabels,
  type FactorPlanItem,
} from './factor-plan';
import { usePanelDraft } from './panel-drafts';

type Draft = {
  grades: Record<string, string>;
  texts: Record<string, string>;
  files: Record<string, string[]>;
  finalGrade: string;
  reason: string;
};

const grades = ['I', 'II', 'III'] as const;
const PRECISION = 'precision';
/** Exigências da Tabela 3 para os itens que só o profissional avalia. */
const criteria: Record<string, Record<(typeof grades)[number], string>> = {
  characterization: {
    I: 'Adoção de situação paradigma',
    II: 'Completa quanto aos fatores usados no tratamento',
    III: 'Completa quanto a todos os fatores analisados',
  },
  market_data_identification: {
    I: 'Características dos dados correspondentes aos fatores usados',
    II: 'Todas as características analisadas dos dados',
    III: 'Todas as características analisadas, com foto e observação local',
  },
};

/**
 * Avaliação profissional da fundamentação de fatores (Tabelas 3 e 4): o avaliador dá o grau dos
 * itens 1 e 3 e o grau final; o núcleo confere o que o caso congelado sustenta ao registrar.
 */
export function FactorFramingPanel({
  client,
  execution,
  result,
  professional,
  registration,
  editable,
  evidenceFiles,
  onRecord,
}: {
  client: AimobClient;
  execution: RuntimeExecution;
  result: FactorMeanIntervalResult;
  professional: string;
  registration: string;
  editable: boolean;
  evidenceFiles: NonNullable<RuntimeDocument['evidence']>;
  onRecord: (input: unknown) => Promise<void>;
}) {
  const subjectId = result.subject_property_id;
  const plan = useQuery(factorPlanQuery(client, execution, result));
  const [draft, setDraft, clearDraft] = usePanelDraft<Draft>(
    `framing:${execution.id}/${execution.resultHash}/${subjectId}`,
    () => ({ grades: {}, texts: {}, files: {}, finalGrade: '', reason: '' }),
  );
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');

  if (plan.error) return <p role="alert">{plan.error.message}</p>;
  if (!plan.data) return <p>Lendo os itens da Tabela 3…</p>;
  const { table3, table4, source } = plan.data;
  const files = evidenceFiles.filter(file => file.subjectIds.includes(subjectId));
  const { state, qualifiedGrade, reason: precisionReason } = result.meanInterval.precision;
  const precisionGrade = qualifiedGrade === 'not_enquadrado' ? null : qualifiedGrade;

  const setText = (key: string, value: string) =>
    setDraft(current => ({ ...current, texts: { ...current.texts, [key]: value } }));
  const toggleFile = (key: string, id: string, checked: boolean) =>
    setDraft(current => {
      const others = (current.files[key] ?? []).filter(file => file !== id);
      return { ...current, files: { ...current.files, [key]: checked ? [...others, id] : others } };
    });
  const statement = (key: string, reference: string) => ({
    justification: draft.texts[key] ?? '',
    references: [reference],
    evidenceIds: draft.files[key] ?? [],
  });

  async function record() {
    setPending(true);
    setError('');
    try {
      await onRecord({
        executionId: execution.id,
        subjectId,
        resultHash: execution.resultHash,
        snapshotHash: execution.snapshotHash,
        profileHash: source.profile.profileHash,
        professionalName: professional,
        professionalRegistration: registration,
        finalGrade: draft.finalGrade || null,
        justification: draft.reason,
        itemJudgments: table3.items
          .filter(item => item.evaluation === 'professional' || draft.texts[item.id]?.trim())
          .map(item => ({
            itemId: item.id,
            grade: (item.evaluation === 'professional' && draft.grades[item.id]) || null,
            ...statement(item.id, `${table3.referenceId}:item${item.id}`),
          })),
        diagnosticReviews: [],
        additionalRequirements:
          draft.finalGrade === 'III'
            ? table4.gradeIIIRequirements.map(({ key }) => ({
                key,
                ...statement(key, 'NBR2-9.2.2.1'),
              }))
            : [],
        precisionJustification: precisionGrade ? null : statement(PRECISION, 'NBR2-9.2.3-T5'),
        transformedEstimand: null,
      });
      clearDraft();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Não foi possível registrar a avaliação.');
    } finally {
      setPending(false);
    }
  }

  const justificationField = (key: string, label: string) => (
    <>
      <label>
        {label}
        <textarea
          maxLength={4000}
          value={draft.texts[key] ?? ''}
          onChange={e => setText(key, e.target.value)}
        />
      </label>
      {files.length > 0 && (
        <fieldset>
          <legend>Evidências do avaliando</legend>
          {files.map(file => (
            <label className="runtime-checkbox" key={file.id}>
              <input
                type="checkbox"
                checked={(draft.files[key] ?? []).includes(file.id)}
                onChange={e => toggleFile(key, file.id, e.target.checked)}
              />
              {file.originalName} · {file.origin}
            </label>
          ))}
        </fieldset>
      )}
    </>
  );

  return (
    <section className="runtime-card" aria-label="Avaliação da fundamentação de fatores">
      <h2>Fundamentação de fatores: avaliação profissional</h2>
      <p>
        {source.profile.label} · {source.profile.profileVersion}. Os itens 2 e 4 da Tabela 3 vêm do
        cálculo congelado; os itens 1 e 3 só têm o grau que você registrar aqui.
      </p>
      <fieldset disabled={!editable || pending}>
        <legend>Julgamento sobre esta execução e este avaliando</legend>
        <p>
          Justifique os itens 1 e 3 e todo item não atendido ou abaixo do grau final. Cada registro
          é imutável.
        </p>
        {table3.items.map(item => (
          <div key={item.id}>
            <h4>
              Item {item.id} · {factorItemLabels[item.key]}
            </h4>
            {item.evaluation === 'professional' ? (
              <GradeSelect
                item={item}
                value={draft.grades[item.id] ?? ''}
                onChange={grade =>
                  setDraft(current => ({
                    ...current,
                    grades: { ...current.grades, [item.id]: grade },
                  }))
                }
              />
            ) : (
              <p>
                Grau calculado: {item.candidateGrade ?? 'não atendido'}. {item.reasons.join(' ')}
              </p>
            )}
            {justificationField(item.id, `Justificativa do item ${item.id}`)}
          </div>
        ))}
        <p>
          Precisão pela amplitude do IC80: {precisionGrade ? `Grau ${precisionGrade}` : 'sem grau'}.{' '}
          {state === 'not_qualified' && precisionReason}
          {qualifiedGrade === 'not_enquadrado' && 'A amplitude passa do último limite da Tabela 5.'}
        </p>
        {!precisionGrade && justificationField(PRECISION, 'Justificativa da precisão')}
        <label>
          Grau final de fundamentação
          <select
            value={draft.finalGrade}
            onChange={e => setDraft(current => ({ ...current, finalGrade: e.target.value }))}
          >
            <option value="">Sem grau — justificar itens não atendidos</option>
            {grades.map(grade => (
              <option key={grade}>{grade}</option>
            ))}
          </select>
        </label>
        {draft.finalGrade === 'III' && (
          <>
            <p>O Grau III também exige os requisitos de 9.2.2.1.</p>
            {table4.gradeIIIRequirements.map(({ key }) => (
              <div key={key}>{justificationField(key, factorRequirementLabels[key] ?? key)}</div>
            ))}
          </>
        )}
        <label>
          Justificativa do enquadramento
          <textarea
            maxLength={4000}
            value={draft.reason}
            onChange={e => setDraft(current => ({ ...current, reason: e.target.value }))}
          />
        </label>
        <button onClick={() => void record()}>
          {pending ? 'Registrando…' : 'Registrar avaliação da fundamentação'}
        </button>
      </fieldset>
      {error && (
        <p role="alert" className="runtime-error">
          {error}
        </p>
      )}
    </section>
  );
}

function GradeSelect({
  item,
  value,
  onChange,
}: {
  item: FactorPlanItem;
  value: string;
  onChange: (grade: string) => void;
}) {
  // O plano limita o item quando o caso declara situação paradigma.
  const limit = item.gradeCeiling ? grades.indexOf(item.gradeCeiling) : grades.length - 1;
  return (
    <label>
      Grau do item {item.id}
      <select value={value} onChange={e => onChange(e.target.value)}>
        <option value="">Não atendido</option>
        {grades.slice(0, limit + 1).map(grade => (
          <option key={grade} value={grade}>
            {grade} · {criteria[item.key]?.[grade]}
          </option>
        ))}
      </select>
    </label>
  );
}
