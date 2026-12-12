/** Terreno do evolutivo: origem, compatibilidade com o avaliando e atualização de data-base. */
import type {
  EvolutiveAdoptedDecision,
  EvolutiveDateUpdate,
  EvolutiveExternalReport,
  EvolutiveLand,
} from '@aimob/contracts';
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import type { AimobClient } from './api';
import { DeclarationFields, EvidenceChoices, PriceField } from './CostFields';
import {
  compatibilityStateLabels,
  dimensionLabels,
  landBaseDate,
  landMethodLabels,
  newDateUpdate,
  withEvidence,
  withLandMethod,
} from './cost-evolutive';
import { TextField, type Evidence } from './IncomeFields';
import { formatExact } from './income-schedule';

const gradeLabel = (grade: number | null | undefined) =>
  grade ? `grau ${'I'.repeat(grade)}` : 'sem grau declarado';

function DecisionFacts({ decision }: { decision: EvolutiveAdoptedDecision }) {
  return (
    <p>
      Decisão adotada em “{decision.appraisalTitle}” para {decision.subjectDesignation}: R${' '}
      {formatExact(decision.value)}, data-base {decision.baseDate}, {gradeLabel(decision.foundationGrade)}.
      Responsável: {decision.professionalName} ({decision.professionalRegistration}). Selo{' '}
      <code>{decision.decisionHash.slice(0, 12)}</code>.
    </p>
  );
}

function ReportFields({
  report,
  evidence,
  onChange,
}: {
  report: EvolutiveExternalReport;
  evidence: readonly Evidence[];
  onChange: (report: EvolutiveExternalReport) => void;
}) {
  const update = (patch: Partial<EvolutiveExternalReport>) => onChange({ ...report, ...patch });
  return (
    <fieldset aria-label="Laudo externo">
      <legend>Laudo externo do terreno</legend>
      <TextField label="Título do laudo" value={report.title} onChange={title => update({ title })} />
      <label>
        Método do terreno
        <select
          value={report.method}
          onChange={event =>
            onChange(withLandMethod(report, event.target.value as EvolutiveExternalReport['method']))
          }
        >
          {Object.entries(landMethodLabels).map(([method, label]) => (
            <option key={method} value={method}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {report.comparativeImpossibility && (
        <DeclarationFields
          legend="Impossibilidade do comparativo"
          value={report.comparativeImpossibility}
          evidence={evidence}
          onChange={comparativeImpossibility => update({ comparativeImpossibility })}
        />
      )}
      <TextField label="Autor do laudo" value={report.author} onChange={author => update({ author })} />
      <TextField label="Credencial" value={report.credential} onChange={credential => update({ credential })} />
      <label>
        Data-base do laudo
        <input
          type="date"
          value={report.baseDate}
          onChange={event => event.target.value && update({ baseDate: event.target.value })}
        />
      </label>
      <PriceField label="Área do terreno (m²)" value={report.area} onChange={area => update({ area })} />
      <PriceField label="Valor do terreno (R$)" value={report.amount} onChange={amount => update({ amount })} />
      <label>
        Grau de fundamentação do laudo
        <select
          value={report.foundationGrade ?? ''}
          onChange={event =>
            update({ foundationGrade: event.target.value ? (Number(event.target.value) as 1 | 2 | 3) : null })
          }
        >
          <option value="">Não declarado</option>
          <option value={1}>I</option>
          <option value={2}>II</option>
          <option value={3}>III</option>
        </select>
      </label>
      <TextField
        label="Limitações do laudo"
        value={report.limitations}
        multiline
        onChange={limitations => update({ limitations })}
      />
      <EvidenceChoices
        cited={report.evidenceIds ?? []}
        evidence={evidence}
        onChange={ids => onChange(withEvidence(report, ids))}
      />
      {!report.evidenceIds?.length && (
        <p>Sem a evidência do laudo anexada, o cenário que usa este terreno é recusado.</p>
      )}
    </fieldset>
  );
}

function UpdateFields({
  value,
  evidence,
  onChange,
}: {
  value: EvolutiveDateUpdate;
  evidence: readonly Evidence[];
  onChange: (value: EvolutiveDateUpdate) => void;
}) {
  const update = (patch: Partial<EvolutiveDateUpdate>) => onChange({ ...value, ...patch });
  return (
    <fieldset aria-label="Atualização de data-base">
      <legend>Atualização do valor para a data-base do caso</legend>
      <TextField
        label="Índice ou pesquisa"
        value={value.indexOrResearch}
        onChange={indexOrResearch => update({ indexOrResearch })}
      />
      <TextField label="Período" value={value.period} onChange={period => update({ period })} />
      <TextField label="Fórmula" value={value.formula} onChange={formula => update({ formula })} />
      <TextField label="Limites da atualização" value={value.limits} onChange={limits => update({ limits })} />
      <PriceField
        label="Valor atualizado (R$)"
        value={value.updatedValue}
        onChange={updatedValue => update({ updatedValue })}
      />
      <EvidenceChoices
        cited={value.evidenceIds ?? []}
        evidence={evidence}
        onChange={ids => onChange(withEvidence(value, ids))}
      />
    </fieldset>
  );
}

/** Divergência de data-base: o valor do terreno só entra com a atualização declarada. */
function DateReconciliation({
  land,
  baseDate,
  evidence,
  onChange,
}: {
  land: EvolutiveLand;
  baseDate: string;
  evidence: readonly Evidence[];
  onChange: (land: EvolutiveLand) => void;
}) {
  const sourceDate = landBaseDate(land);
  const withdraw = () => {
    const { update: _, ...rest } = land;
    onChange(rest);
  };
  if (sourceDate === baseDate) {
    if (!land.update) return null;
    return (
      <p role="alert">
        O terreno já está na data-base do caso.{' '}
        <button type="button" onClick={withdraw}>
          Retirar a atualização
        </button>
      </p>
    );
  }
  return (
    <>
      <p>
        O terreno é de {sourceDate} e o caso de {baseDate}.{' '}
        {land.update ? (
          <button type="button" onClick={withdraw}>
            Retirar a atualização
          </button>
        ) : (
          <button type="button" onClick={() => onChange({ ...land, update: newDateUpdate() })}>
            Declarar a atualização do valor
          </button>
        )}
      </p>
      {land.update && (
        <UpdateFields
          value={land.update}
          evidence={evidence}
          onChange={update => onChange({ ...land, update })}
        />
      )}
    </>
  );
}

export function EvolutiveLandFields({
  land,
  baseDate,
  evidence,
  onChange,
  onRemove,
}: {
  land: EvolutiveLand;
  baseDate: string;
  evidence: readonly Evidence[];
  onChange: (land: EvolutiveLand) => void;
  /** Ausente quando o terreno é usado por um cenário. */
  onRemove?: (() => void) | undefined;
}) {
  const { origin } = land;
  return (
    <fieldset aria-label={`Fonte ${land.id}`}>
      <legend>Fonte do terreno {land.id}</legend>
      <TextField
        label="Designação do terreno"
        value={land.designation}
        onChange={designation => onChange({ ...land, designation })}
      />
      {origin.kind === 'internal' ? (
        <DecisionFacts decision={origin.decision} />
      ) : (
        <ReportFields
          report={origin.report}
          evidence={evidence}
          onChange={report => onChange({ ...land, origin: { kind: 'external', report } })}
        />
      )}
      <DateReconciliation land={land} baseDate={baseDate} evidence={evidence} onChange={onChange} />
      <fieldset aria-label="Compatibilidade com o avaliando">
        <legend>Compatibilidade com o avaliando</legend>
        {land.compatibility.map((check, index) => {
          const replace = (next: typeof check) =>
            onChange({
              ...land,
              compatibility: land.compatibility.map((item, at) => (at === index ? next : item)),
            });
          const label = dimensionLabels[check.dimension];
          return (
            <div className="runtime-form-grid" role="group" aria-label={label} key={check.dimension}>
              <label>
                {label}
                <select
                  value={check.state}
                  onChange={event => replace({ ...check, state: event.target.value as typeof check.state })}
                >
                  {Object.entries(compatibilityStateLabels).map(([state, text]) => (
                    <option key={state} value={state}>
                      {text}
                    </option>
                  ))}
                </select>
              </label>
              <TextField
                label="Motivo"
                value={check.statement}
                onChange={statement => replace({ ...check, statement })}
              />
              <EvidenceChoices
                cited={check.evidenceIds ?? []}
                evidence={evidence}
                onChange={ids => replace(withEvidence(check, ids))}
              />
            </div>
          );
        })}
      </fieldset>
      {onRemove && (
        <button type="button" onClick={onRemove}>
          Retirar terreno
        </button>
      )}
    </fieldset>
  );
}

/** Acrescenta um terreno: laudo externo ou decisão de valor total adotada nesta base. */
export function LandSourceChooser({
  client,
  onExternal,
  onInternal,
}: {
  client: AimobClient;
  onExternal: () => void;
  onInternal: (decision: EvolutiveAdoptedDecision) => void;
}) {
  const [requested, setRequested] = useState(false);
  const decisions = useQuery({
    queryKey: ['land-decisions'],
    queryFn: () => client.listLandDecisions(),
    enabled: requested,
    staleTime: 0,
    retry: false,
  });
  return (
    <div role="group" aria-label="Acrescentar terreno">
      <button type="button" onClick={onExternal}>
        Usar laudo externo do terreno
      </button>{' '}
      <button
        type="button"
        disabled={decisions.isFetching}
        onClick={() => (requested ? void decisions.refetch() : setRequested(true))}
      >
        Buscar terrenos adotados nesta base
      </button>
      {decisions.error && <p role="alert">{decisions.error.message}</p>}
      {decisions.data?.length === 0 && (
        <p>
          Nenhuma decisão desta base serve de terreno: só entra valor total em R$, com o registro
          íntegro. Valor unitário não é convertido em valor do terreno.
        </p>
      )}
      {decisions.data?.map(decision => (
        <div key={decision.decisionId}>
          <DecisionFacts decision={decision} />
          <button type="button" onClick={() => onInternal(decision)}>
            Usar {decision.subjectDesignation} como terreno
          </button>
        </div>
      ))}
    </div>
  );
}
