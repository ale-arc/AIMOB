import { useQuery, type UseQueryResult } from '@tanstack/react-query';
import { isFactorMeanInterval, type RuntimeExecution } from '@aimob/contracts';
import {
  integrityIncidents,
  object,
  verifiedRecords,
  type DecisionRecord,
  type ReportKind,
  type ReportRecord,
  type SealedListItem,
  type SubjectConclusion,
} from '../api';
import type { useAdoption } from '../adoption';
import { AdoptionPanel } from '../AdoptionPanel';
import { FactorFramingPanel } from '../FactorFramingPanel';
import { ReportModalityPanel } from '../ReportModality';
import { targetStep } from '../report-modality';
import { FramingReviewChoice, FramingReviewSection } from './report/FramingReviewSection';
import { RecordedDecisions } from './report/RecordedDecisions';
import { ReportVersions } from './report/ReportVersions';
import { IntegrityIncidentNote } from './shared/IntegrityIncidentNote';
import { methodLabel } from './shared/labels';
import type { StepProps } from './shared/step-props';
import type { valueResults as projectValueResults } from './conclusion';
import type { ReportSelection } from './useReportSelection';

/** Etapa Laudo: enquadramento, decisão profissional e geração do documento. */
export function ReportStep({
  client,
  appraisal,
  document,
  canEdit,
  dirty,
  pending,
  act,
  openStep,
  run,
  valueResults,
  onSelectExecution,
  pair,
  adoptable,
  adoption,
  subjectId,
  onSelectSubject,
  decisionReason,
  onDecisionReasonChange,
  selection,
  decisions,
  reports,
  refetchExecutions,
  refetchConclusion,
}: Pick<
  StepProps,
  'client' | 'appraisal' | 'document' | 'canEdit' | 'dirty' | 'pending' | 'act' | 'openStep'
> & {
  run: RuntimeExecution | undefined;
  /** Execuções com valor adotável segundo o estado de conclusão do núcleo. */
  valueResults: ReturnType<typeof projectValueResults>;
  onSelectExecution: (executionId: string) => void;
  /** Projeção do núcleo para a execução e o avaliando selecionados. */
  pair: SubjectConclusion | undefined;
  /** Execução selecionada quando o núcleo a declara adotável para o avaliando. */
  adoptable: RuntimeExecution | undefined;
  adoption: ReturnType<typeof useAdoption>;
  subjectId: string;
  onSelectSubject: (subjectId: string) => void;
  decisionReason: string;
  onDecisionReasonChange: (reason: string) => void;
  selection: ReportSelection;
  decisions: UseQueryResult<SealedListItem<DecisionRecord>[]>;
  reports: UseQueryResult<ReportRecord[]>;
  refetchExecutions: () => Promise<unknown>;
  refetchConclusion: () => Promise<unknown>;
}) {
  const {
    professional,
    setProfessional,
    registration,
    setRegistration,
    decisionId,
    setDecisionId,
    framingReviewId,
    setFramingReviewId,
  } = selection;
  const framingReviews = useQuery({
    queryKey: ['framing-reviews', appraisal.id],
    queryFn: () => client.listFramingReviews(appraisal.id),
  });
  const reviews = verifiedRecords(framingReviews.data ?? []);
  // Julgamentos que o núcleo vinculou a esta execução e a este avaliando.
  const bound = pair?.reviews ?? [];
  const matchingReviews = reviews.filter(review =>
    bound.some(item => item.framingReviewId === review.id),
  );
  const selectedReview = matchingReviews.find(review => review.id === framingReviewId);
  const selectedBound = bound.find(item => item.framingReviewId === selectedReview?.id);
  const gradeIII = selectedBound?.requiresPointEstimate ?? false;
  // Por que o núcleo recusaria a decisão com a escolha atual de julgamento.
  const blocked = selectedBound ? selectedBound.refusal : pair?.withoutReviewRefusal;

  const reviewEditable =
    canEdit && !dirty && !pending && run?.revision === appraisal.revision;

  async function recordReview(input: unknown) {
    const review = await client.recordFramingReview(appraisal.id, object(input));
    setFramingReviewId(review.id);
    await Promise.all([framingReviews.refetch(), refetchConclusion()]);
  }

  async function adopt() {
    await act(async () => {
      if (!adoptable) {
        throw new Error('Selecione uma execução concluída para adotar o valor.');
      }
      const next = await client.recordDecision(appraisal.id, {
        executionId: adoptable.id,
        subjectId,
        ...adoption.decisionFields(),
        justification: decisionReason,
        professionalName: professional,
        professionalRegistration: registration,
        ...(selectedReview ? { framingReviewId } : {}),
      });
      setDecisionId(next.id);
      // Justificativa e valor agora pertencem à decisão registrada; não são mais edição.
      onDecisionReasonChange('');
      adoption.settle();
      await Promise.all([decisions.refetch(), refetchConclusion()]);
    });
  }

  async function generate(kind: ReportKind) {
    await act(async () => {
      await client.generateReportDocx(appraisal.id, decisionId, kind);
      await reports.refetch();
      await refetchExecutions();
    });
  }

  return (
    <>
      <section className="runtime-card">
        <h2>Decisão profissional e documento</h2>
        <p>
          A estimativa calculada é uma base. O responsável adota o valor e registra sua
          justificativa. O registro profissional informado permanece declarado.
        </p>
        <label>
          Resultado para adoção
          <select
            aria-label="Resultado para adoção"
            value={run?.id ?? ''}
            onChange={e => onSelectExecution(e.target.value)}
          >
            <option value="">Selecione uma execução</option>
            {valueResults.map(item => (
              <option key={item.id} value={item.id}>
                {methodLabel[item.method]} · revisão {item.revision} · {item.id.slice(0, 8)}
              </option>
            ))}
          </select>
        </label>
        <div className="runtime-form-grid">
          <label>
            Avaliando
            <select value={subjectId} onChange={e => onSelectSubject(e.target.value)}>
              {document.subjects.map(subject => (
                <option key={subject.id} value={subject.id}>
                  {subject.designation}
                </option>
              ))}
            </select>
          </label>
          <label>
            Responsável técnico
            <input
              value={professional}
              onChange={e => setProfessional(e.target.value)}
            />
          </label>
          <label>
            Registro profissional
            <input
              value={registration}
              onChange={e => setRegistration(e.target.value)}
            />
          </label>
        </div>
        {run?.method === 'regression' && run.result && (
          <FramingReviewSection
            run={run}
            result={run.result}
            document={document}
            subjectId={subjectId}
            selection={selection}
            editable={reviewEditable}
            reviews={reviews}
            matchingReviews={matchingReviews}
            error={framingReviews.error}
            onRecord={recordReview}
          />
        )}
        {run?.method === 'factors' &&
          run.result &&
          isFactorMeanInterval(run.result) &&
          run.result.subject_property_id === subjectId && (
            <>
              <FactorFramingPanel
                key={`${run.id}/${subjectId}`}
                client={client}
                execution={run}
                result={run.result}
                professional={professional}
                registration={registration}
                editable={reviewEditable}
                evidenceFiles={document.evidence ?? []}
                onRecord={recordReview}
              />
              <FramingReviewChoice
                selection={selection}
                reviews={reviews}
                matchingReviews={matchingReviews}
                error={framingReviews.error}
              />
            </>
          )}
        {integrityIncidents(framingReviews.data ?? []).map(incident => (
          <IntegrityIncidentNote
            key={incident.id}
            record="Enquadramento"
            identity={incident.id.slice(0, 8)}
            reason={incident.reason}
          />
        ))}
        {run && pair?.refusal && <p className="runtime-notice">{pair.refusal}</p>}
        {adoptable && blocked && <p className="runtime-notice">{blocked}</p>}
        {adoptable && (
          <AdoptionPanel
            adoption={adoption}
            unit={document.dependent.unit}
            gradeIII={gradeIII}
            disabled={!canEdit}
          />
        )}
        <label>
          Justificativa da adoção
          <textarea
            id="journey-decision-reason"
            value={decisionReason}
            onChange={e => onDecisionReasonChange(e.target.value)}
          />
        </label>
        <div className="runtime-actions">
          <button
            disabled={!canEdit || pending || !adoptable || Boolean(blocked)}
            onClick={adopt}
          >
            Registrar decisão
          </button>
        </div>
        <RecordedDecisions
          client={client}
          appraisalId={appraisal.id}
          decisions={decisions.data}
          error={decisions.error}
          decisionId={decisionId}
          onSelect={setDecisionId}
        />
        <ReportModalityPanel
          id="journey-report-modality"
          client={client}
          appraisalId={appraisal.id}
          decisionId={decisionId}
          disabled={!canEdit || pending}
          onGenerate={generate}
          onNavigate={target => {
            if (target.subjectId) onSelectSubject(target.subjectId);
            openStep(targetStep(target));
          }}
        />
      </section>

      <ReportVersions client={client} reports={reports.data} act={act} />
    </>
  );
}
