import type { RuntimeExecution } from '@aimob/contracts';
import {
  isFactorHomogenization,
  isFactorMeanInterval,
  isFactorPreparation,
  isFactorSanitationPreview,
} from '@aimob/contracts';
import { FactorPreparationView } from '../FactorPreparation';
import { FactorHomogenizationEvidence } from '../FactorHomogenization';
import { FactorSanitationPreviewEvidence } from '../FactorSanitationPreview';
import { FactorSampleJudgments } from '../FactorSampleJudgments';
import { FactorMeanIntervalEvidence } from '../FactorMeanInterval';
import { FactorDocumentaryFramingRead } from '../FactorDocumentaryFraming';
import { FactorValueConversionRead } from '../FactorValueConversion';
import { FactorDocuments } from '../FactorDocuments';
import { InferenceDiagnosticsPanel } from '../InferenceDiagnostics';
import { InferenceEvidencePanel } from '../InferenceScope';
import { ModelBehaviorPanel } from '../ModelBehaviorPanel';
import { ModelSearchPanel } from '../ModelSearchPanel';
import { RetransformationEvidence } from '../Retransformation';
import { SanitationPanel } from '../SanitationPanel';
import { applyDecisions } from '../sanitation';
import { SupportPanel } from '../SupportPanel';
import type { IntegrityIncident } from '../api';
import { ConversionList } from './shared/ConversionList';
import { IntegrityIncidentNote } from './shared/IntegrityIncidentNote';
import { methodLabel, statusLabel } from './shared/labels';
import { RegressionResult } from './shared/RegressionResult';
import type { StepProps } from './shared/step-props';
import { PublishedFields } from '../PublishedFields';

/** Etapa Resultado: execuções, evidências do modelo e escolha de candidato da busca. */
export function ResultStep({
  client,
  appraisal,
  document,
  canEdit,
  dirty,
  change,
  setDocument,
  onSaved,
  openStep,
  run,
  executions,
  incidents,
  onSelectExecution,
  onPartialSearchChoice,
}: Pick<
  StepProps,
  | 'client'
  | 'appraisal'
  | 'document'
  | 'canEdit'
  | 'dirty'
  | 'change'
  | 'setDocument'
  | 'onSaved'
  | 'openStep'
> & {
  run: RuntimeExecution | undefined;
  executions: readonly RuntimeExecution[];
  /** Execuções que divergem do selo: mostradas, fora da escolha. */
  incidents: readonly IntegrityIncident[];
  onSelectExecution: (executionId: string) => void;
  /** Escolha feita em busca parcial: vira justificativa da revisão e exige confirmação. */
  onPartialSearchChoice: (reason: string) => void;
}) {
  return (
    <section className="runtime-card">
      <h2>Execuções e resultados</h2>
      <select
        aria-label="Execução"
        value={run?.id ?? ''}
        onChange={e => onSelectExecution(e.target.value)}
      >
        <option value="">Selecione uma execução</option>
        {executions.map(item => (
            <option key={item.id} value={item.id}>
              {methodLabel[item.method]} · revisão {item.revision} ·{' '}
              {statusLabel[item.status]}
            </option>
          ))}
      </select>
      {incidents.map(incident => (
        <IntegrityIncidentNote
          key={incident.id}
          record="Execução"
          identity={incident.id.slice(0, 8)}
          reason={incident.reason}
        />
      ))}
      {run && (
        <p>
          {statusLabel[run.status] ?? run.status} · entrada {run.inputHash.slice(0, 12)}
        </p>
      )}
      {run?.error && (
        <p role="alert" className="runtime-error">
          {run.error}
        </p>
      )}
      {run?.method === 'model-search' && run.result && (
        <ModelSearchPanel
          key={run.id}
          result={run.result}
          revision={run.revision}
          executionId={run.id}
          editable={canEdit && !dirty}
          onSelect={(candidate, justification) => {
            const transformations: Record<string, string> = {};
            for (const variable of candidate.variables) {
              transformations[variable.key] = variable.transform;
            }
            const metric = run.result!.ranking_metric;
            const value = (candidate as Record<string, unknown>)[metric];
            change({
              independentVariables: Object.keys(transformations),
              transformations,
              dependentTransformation: candidate.dependent_transform,
              // Vínculo com a busca selada; o núcleo confere busca, selo, critério e obsolescência.
              searchSelection:
                run.resultHash && typeof value === 'number'
                  ? {
                      executionId: run.id,
                      resultHash: run.resultHash,
                      candidateHash: candidate.candidate_hash,
                      criterion: { metric, value },
                      model: {
                        dependentTransformation: candidate.dependent_transform,
                        variables: candidate.variables.map(({ key, transform }) => ({ key, transform })),
                      },
                      ...(justification.trim() ? { justification: justification.trim() } : {}),
                    }
                  : undefined,
            });
            if (run.result?.truncated) {
              onPartialSearchChoice(
                `Escolha em busca parcial ${run.id}: ${run.result.evaluated_candidates}/${run.result.total_candidates} combinações examinadas. ${justification}`,
              );
            }
            openStep('Modelos');
          }}
        />
      )}
      {run?.method === 'regression' && run.result && (
        <>
          <RegressionResult
            key={`resultado-${run.id}`}
            result={run.result}
            document={document}
            conversions={run.conversions}
            signChecks={run.signChecks}
            sanitation={
              <SanitationPanel
                result={run.result}
                executionId={run.id}
                currentSampleHash={appraisal.sampleHash}
                editable={canEdit && !dirty}
                onExclude={async decisions => {
                  const next = await client.updateAppraisal(
                    appraisal.id,
                    appraisal.revision,
                    applyDecisions(appraisal.document, decisions, true),
                    `Exclusão assistida de ${decisions.length} elemento(s) a partir da execução ${run.id}.`,
                  );
                  setDocument(next.document);
                  onSaved(next);
                }}
              />
            }
          />
          <ModelBehaviorPanel
            key={run.id}
            client={client}
            execution={run}
            latest={executions.find(
              item => item.method === 'regression' && item.status === 'completed',
            )}
            result={run.result}
            document={appraisal.document}
            editable={canEdit && !dirty}
            onSaveVerdicts={async (modelCoherence, justification) => {
              const next = await client.updateAppraisal(
                appraisal.id,
                appraisal.revision,
                { ...appraisal.document, modelCoherence },
                justification,
              );
              onSaved(next);
            }}
          />
          <SupportPanel
            key={`suporte-${run.id}`}
            execution={run}
            result={run.result}
            document={appraisal.document}
            editable={canEdit && !dirty}
            onSaveNotes={async (supportNotes, justification) => {
              const next = await client.updateAppraisal(
                appraisal.id,
                appraisal.revision,
                { ...appraisal.document, supportNotes },
                justification,
              );
              onSaved(next);
            }}
          />
          <InferenceEvidencePanel result={run.result} />
          <InferenceDiagnosticsPanel result={run.result} />
          <RetransformationEvidence result={run.result} />
        </>
      )}
      {run?.method === 'factors' && run.result && isFactorPreparation(run.result) && (
        <FactorPreparationView result={run.result} />
      )}
      {run?.method === 'factors' && run.result && isFactorHomogenization(run.result) && (
        <FactorHomogenizationEvidence result={run.result} />
      )}
      {run?.method === 'factors' && run.result && isFactorSanitationPreview(run.result) && (
        <>
          <FactorSanitationPreviewEvidence result={run.result} />
          <FactorSampleJudgments
            client={client}
            appraisal={appraisal}
            execution={run}
            result={run.result}
            disabled={!canEdit || dirty}
            onSaved={onSaved}
          />
        </>
      )}
      {run?.method === 'factors' && run.result && isFactorMeanInterval(run.result) && (
        <>
          <FactorMeanIntervalEvidence result={run.result} />
          <FactorDocumentaryFramingRead client={client} execution={run} result={run.result} />
          <FactorValueConversionRead client={client} execution={run} result={run.result} />
          <FactorDocuments client={client} execution={run} result={run.result} />
        </>
      )}
      {run?.method === 'factors' &&
        run.result &&
        !isFactorMeanInterval(run.result) &&
        !isFactorPreparation(run.result) &&
        !isFactorHomogenization(run.result) &&
        !isFactorSanitationPreview(run.result) && (
        <>
          <ConversionList document={document} conversions={run.conversions} />
          <PublishedFields caption="Resultado histórico de fatores" value={run.result} />
        </>
      )}
    </section>
  );
}
