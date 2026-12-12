import { useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { withCoherentSearchSelection, type RuntimeAppraisal } from '@aimob/contracts';
import {
  integrityIncidents,
  object,
  verifiedRecords,
  type AimobClient,
  type LocalProfile,
} from './api';
import { useAdoption } from './adoption';
import { journey as buildJourney, type JourneyStep, type PendingTarget } from './journey';
import { JourneyPanel } from './JourneyPanel';
import { RecoveryOffers, RecoveryStatusLine } from './RecoveryPanel';
import { webRecoveryStore, newEditSessionId, type RecoveryDraft, type RecoveryStore } from './recovery';
import type { PendingChanges } from './TransitionDialog';
import { useRecovery } from './useRecovery';
import { PanelDraftContext, panelDraftPending, usePanelDraftRegistry } from './panel-drafts';
import { CaseStep } from './workbench/CaseStep';
import { DossierStep } from './workbench/DossierStep';
import { HistoryStep } from './workbench/HistoryStep';
import { useScenarioReferences } from './useScenarioReferences';
import { ModelsStep } from './workbench/ModelsStep';
import { ReportStep } from './workbench/ReportStep';
import { ResultStep } from './workbench/ResultStep';
import { SampleStep } from './workbench/SampleStep';
import { SubjectsStep } from './workbench/SubjectsStep';
import { VariablesStep } from './workbench/VariablesStep';
import { WorkbenchHeading } from './workbench/WorkbenchHeading';
import { conclusionPair, valueResults } from './workbench/conclusion';
import type { StepProps } from './workbench/shared/step-props';
import { useAsyncAction } from './workbench/useAsyncAction';
import { unwrittenReason } from './workbench/revision-reason';
import { useDocumentDraft } from './workbench/useDocumentDraft';
import { usePendingChangesBridge } from './workbench/usePendingChangesBridge';
import { useReportSelection } from './workbench/useReportSelection';

const defaultRecoveryStore = webRecoveryStore();

export function Workbench({
  client,
  appraisal,
  profile,
  onSaved,
  recoveryStore = defaultRecoveryStore,
  instanceId: givenInstanceId,
  recoveryDebounceMs,
  onPendingChanges,
}: {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  profile?: LocalProfile | undefined;
  onSaved: (next: RuntimeAppraisal) => void;
  recoveryStore?: RecoveryStore;
  /** Identidade da sessão de edição; uma nova a cada abertura quando não informada. */
  instanceId?: string;
  recoveryDebounceMs?: number;
  /** Trabalho local desta avaliação, para o coordenador de transição; null quando não há. */
  onPendingChanges?: (changes: PendingChanges | null) => void;
}) {
  const [ownSession] = useState(newEditSessionId);
  const instanceId = givenInstanceId ?? ownSession;
  const draft = useDocumentDraft(appraisal);
  const { document, setDocument, reason, reasonDraft, setReasonDraft } = draft;
  const { selectionPending, setSelectionPending, dirty } = draft;
  const scenarioReferences = useScenarioReferences(appraisal.document);
  const [tab, setTab] = useState<JourneyStep>('Caso');
  const { error, pending, act, whilePending } = useAsyncAction();
  const [executionId, setExecutionId] = useState('');
  const [decisionReason, setDecisionReason] = useState('');
  const [subjectId, setSubjectId] = useState(document.subjects[0]?.id ?? '');
  const selection = useReportSelection(profile);

  const canEdit = !pending;

  const runs = useQuery({
    queryKey: ['executions', appraisal.id],
    queryFn: () => client.listExecutions(appraisal.id),
  });
  const reports = useQuery({
    queryKey: ['reports', appraisal.id],
    queryFn: () => client.listReports(appraisal.id),
  });
  const decisions = useQuery({
    queryKey: ['decisions', appraisal.id],
    queryFn: () => client.listDecisions(appraisal.id),
  });
  // Estado de conclusão: o núcleo diz o que é adotável e sob qual julgamento; a UI só lê.
  const conclusion = useQuery({
    queryKey: ['conclusion', appraisal.id],
    queryFn: () => client.conclusionState(appraisal.id),
  });

  // Só o registro conferido tem conteúdo a escolher; o incidente é mostrado na sua lista.
  const executions = verifiedRecords(runs.data ?? []);
  const run =
    executions.find(item => item.id === executionId) ??
    executions.find(item => item.method === 'regression');
  const pair = conclusionPair(conclusion.data, run?.id, subjectId);
  const adoptable = pair && pair.refusal === null ? run : undefined;
  // Rascunhos dos painéis (enquadramento, arbítrio, exclusão, candidato) fora do documento.
  const panels = usePanelDraftRegistry();
  const panelEdits = panelDraftPending(panels.drafts);
  const adoption = useAdoption({
    client,
    appraisalId: appraisal.id,
    executionId: adoptable?.id,
    subjectId,
    registry: panels,
  });

  const guide = buildJourney({
    confirmed: appraisal,
    draft: document,
    selectionPending,
    executions: valueResults(conclusion.data),
    decisions: verifiedRecords(decisions.data ?? []).map(decision => ({
      subjectId: decision.subjectId ?? String(object(decision.document.subject).id ?? ''),
    })),
    reports: verifiedRecords(reports.data ?? []),
    panelEdits,
  });
  const focusedSubject =
    document.subjects.length > 1
      ? document.subjects.find(subject => subject.id === subjectId)?.designation
      : undefined;

  // Justificativas e rascunhos fora do documento também são trabalho local: entram na
  // recuperação, no indicador e na guarda de saída.
  const sideWork = decisionReason.trim() !== '' || panelEdits.length > 0;
  const localWork = dirty || sideWork;
  const recovery = useRecovery({
    store: recoveryStore,
    appraisal,
    instanceId,
    content: {
      document,
      revisionReason: reasonDraft.written,
      restoring: reasonDraft.restoring,
      decisionReason,
      panels: panels.drafts,
    },
    active: localWork,
    ...(recoveryDebounceMs === undefined ? {} : { debounceMs: recoveryDebounceMs }),
  });

  // Cada abertura é um pedido novo: o foco acontece uma vez, depois que a etapa aparece.
  const [focusRequest, setFocusRequest] = useState<{ target: string | undefined }>();
  function open(target: PendingTarget) {
    setTab(target.step);
    if (target.subjectId) setSubjectId(target.subjectId);
    if (target.executionId) setExecutionId(target.executionId);
    setFocusRequest({ target: target.focus });
  }
  useEffect(() => {
    if (!focusRequest?.target) return;
    window.document.getElementById(focusRequest.target)?.focus();
  }, [focusRequest]);

  async function resume(draft: RecoveryDraft) {
    await act(async () => {
      // Reconsulta a base antes de retomar: se ela avançou, a pessoa compara de novo.
      const fresh = await client.getAppraisal(appraisal.id);
      if (fresh.revision !== appraisal.revision || fresh.documentHash !== appraisal.documentHash) {
        onSaved(fresh);
        throw new Error(
          `A avaliação avançou para a revisão ${fresh.revision}. Confira a comparação antes de retomar.`,
        );
      }
      const content = recovery.take(draft);
      setDocument(content.document);
      setReasonDraft({ written: content.revisionReason, restoring: content.restoring });
      setDecisionReason(content.decisionReason);
      panels.replace(content.panels);
      setTab('Caso');
    });
  }

  usePendingChangesBridge(
    localWork,
    { canConfirm: dirty, confirm: save, preserve: recovery.flush, discard: discardLocalWork },
    onPendingChanges,
  );

  /** Descarte explícito: sai a recuperação desta sessão e a edição volta à revisão confirmada. */
  function discardLocalWork() {
    recovery.discard();
    setDocument(appraisal.document);
    setReasonDraft(unwrittenReason);
    setDecisionReason('');
    setSelectionPending(false);
    adoption.restore();
    panels.replace({});
  }

  /** Confirma a revisão; a recuperação local só sai depois do aceite do núcleo. */
  async function save(): Promise<boolean> {
    let saved = false;
    await act(async () => {
      const next = await client.updateAppraisal(
        appraisal.id,
        appraisal.revision,
        // Modelo editado depois da escolha na busca deixa de ser o candidato: o vínculo sai.
        withCoherentSearchSelection(document),
        reason,
      );
      setSelectionPending(false);
      saved = true;
      onSaved(next);
    });
    return saved;
  }

  const step: StepProps = {
    client,
    appraisal,
    document,
    canEdit,
    dirty,
    pending,
    change: draft.change,
    setDocument,
    onSaved,
    openStep: setTab,
    act,
  };

  return (
    <PanelDraftContext.Provider value={panels}>
      <WorkbenchHeading
        appraisal={appraisal}
        title={document.title}
        dirty={dirty}
        canEdit={canEdit}
        pending={pending}
        onConfirm={() => void save()}
      />

      <RecoveryStatusLine status={recovery.status} active={localWork} />
      <RecoveryOffers
        appraisal={appraisal}
        offers={recovery.offers}
        blocked={localWork}
        busy={pending}
        onTake={draft => void resume(draft)}
        onDismiss={recovery.dismiss}
      />

      <JourneyPanel journey={guide} current={tab} subjectLabel={focusedSubject} onOpen={open} />

      {(error || runs.error || reports.error || conclusion.error) && (
        <p role="alert" className="runtime-error">
          {error ||
            runs.error?.message ||
            reports.error?.message ||
            conclusion.error?.message}
        </p>
      )}
      {dirty && (
        <p className="runtime-notice">
          Confirme as alterações antes de executar o método. Cada confirmação cria uma revisão
          auditável.
        </p>
      )}

      {tab === 'Caso' && (
        <CaseStep
          {...step}
          reason={reason}
          restoring={reasonDraft.restoring}
          onReasonChange={draft.writeReason}
        />
      )}
      {tab === 'Variáveis' && <VariablesStep {...step} />}
      {tab === 'Avaliandos' && <SubjectsStep {...step} />}
      {tab === 'Dossiê' && <DossierStep {...step} />}
      {tab === 'Amostra' && <SampleStep {...step} whilePending={whilePending} />}
      {tab === 'Modelos' && (
        <ModelsStep
          {...step}
          scenarioReferences={scenarioReferences}
          onExecuted={async id => {
            setExecutionId(id);
            setTab('Resultado');
            await Promise.all([runs.refetch(), conclusion.refetch()]);
          }}
        />
      )}
      {tab === 'Resultado' && (
        <ResultStep
          {...step}
          run={run}
          executions={executions}
          incidents={integrityIncidents(runs.data ?? [])}
          onSelectExecution={setExecutionId}
          onPartialSearchChoice={draft.choosePartialSearch}
        />
      )}
      {tab === 'Laudo' && (
        <ReportStep
          {...step}
          run={run}
          valueResults={valueResults(conclusion.data)}
          onSelectExecution={setExecutionId}
          pair={pair}
          adoptable={adoptable}
          adoption={adoption}
          subjectId={subjectId}
          onSelectSubject={setSubjectId}
          decisionReason={decisionReason}
          onDecisionReasonChange={setDecisionReason}
          selection={selection}
          decisions={decisions}
          reports={reports}
          refetchExecutions={() => runs.refetch()}
          refetchConclusion={() => conclusion.refetch()}
        />
      )}
      {tab === 'Histórico' && <HistoryStep {...step} onRestore={draft.restore} />}
    </PanelDraftContext.Provider>
  );
}
