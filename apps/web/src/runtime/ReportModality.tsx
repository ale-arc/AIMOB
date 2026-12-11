import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import type {
  AimobClient,
  ReportKind,
  ReportReadiness,
  ReportRequirement,
  ReportTarget,
} from './api';
import { reportKindLabel, targetStep } from './report-modality';

const stateLabel: Record<ReportRequirement['state'], string> = {
  met: 'Atendido',
  pending: 'Pendente',
  professional: 'A cargo do profissional',
};

function RequirementRow({
  requirement,
  onNavigate,
}: {
  requirement: ReportRequirement;
  onNavigate: (target: ReportTarget) => void;
}) {
  const clauses = requirement.references.map(reference => reference.clause).join('; ');
  return (
    <li data-state={requirement.state}>
      <strong>{requirement.label}</strong> <span>{stateLabel[requirement.state]}</span>
      <small> · {clauses}</small>
      <p>{requirement.reason}</p>
      {requirement.state === 'pending' && requirement.target && (
        <button
          type="button"
          className="runtime-link"
          onClick={() => onNavigate(requirement.target!)}
        >
          Ir para {targetStep(requirement.target)}
        </button>
      )}
    </li>
  );
}

function ReadinessList({
  readiness,
  onNavigate,
}: {
  readiness: ReportReadiness;
  onNavigate: (target: ReportTarget) => void;
}) {
  const unreviewed = readiness.profiles.filter(
    profile => profile.validationStatus !== 'professionally_validated',
  );
  return (
    <>
      {unreviewed.length > 0 && (
        <p>
          Lista derivada de perfis ainda não conferidos por profissional (
          {unreviewed.map(p => `${p.profileId} ${p.profileVersion}`).join(', ')}): é uma
          verificação de completude do documento, não uma conferência normativa.
        </p>
      )}
      {readiness.refusals.map(refusal => (
        <p key={refusal.clause} role="alert" className="runtime-error">
          {refusal.reason} ({refusal.clause}).
        </p>
      ))}
      <ul aria-label="Requisitos obrigatórios do laudo">
        {readiness.requirements.map(requirement => (
          <RequirementRow key={requirement.id} requirement={requirement} onNavigate={onNavigate} />
        ))}
      </ul>
    </>
  );
}

/**
 * Escolha da modalidade do laudo e lista dos itens obrigatórios lida do núcleo. O núcleo decide
 * o que é obrigatório e recusa a geração; aqui só se mostra o contrato e se navega até a pendência.
 */
export function ReportModalityPanel({
  id,
  client,
  appraisalId,
  decisionId,
  disabled,
  onGenerate,
  onNavigate,
}: {
  /** Destino de foco: a jornada leva a pessoa à escolha da modalidade antes da geração. */
  id?: string;
  client: AimobClient;
  appraisalId: string;
  decisionId: string;
  disabled: boolean;
  onGenerate: (kind: ReportKind) => void;
  onNavigate: (target: ReportTarget) => void;
}) {
  const [kind, setKind] = useState<ReportKind>('full');
  const readiness = useQuery({
    queryKey: ['report-readiness', appraisalId, decisionId, kind],
    queryFn: () => client.reportReadiness(appraisalId, decisionId, kind),
    enabled: Boolean(decisionId),
  });
  return (
    <fieldset id={id} tabIndex={id ? -1 : undefined} className="runtime-report-modality">
      <legend>Modalidade do laudo</legend>
      {(['full', 'simplified'] as const).map(option => (
        <label key={option}>
          <input
            type="radio"
            name="report-kind"
            value={option}
            checked={kind === option}
            onChange={() => setKind(option)}
          />
          {reportKindLabel[option]}
        </label>
      ))}
      {!decisionId && <p>Selecione uma decisão registrada para ver os itens obrigatórios.</p>}
      {readiness.error && (
        <p role="alert" className="runtime-error">
          {readiness.error.message}
        </p>
      )}
      {readiness.data && <ReadinessList readiness={readiness.data} onNavigate={onNavigate} />}
      <div className="runtime-actions">
        <button
          className="primary"
          disabled={disabled || !decisionId || !readiness.data?.canGenerate}
          onClick={() => onGenerate(kind)}
        >
          Gerar laudo DOCX
        </button>
      </div>
    </fieldset>
  );
}
