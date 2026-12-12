import { useQuery } from '@tanstack/react-query';
import {
  factorMeanIntervalSelection,
  factorSanitationPreviewSelection,
} from '@aimob/contracts';
import { formatNumeric } from '../numeric-format';
import { verifiedRecords, type ExecutionMethod } from '../api';
import { CostCompositionEditor, CostReproductionRead } from '../CostComposition';
import { CostDepreciationEditor, CostReeditionRead } from '../CostDepreciation';
import { CostEvolutiveEditor, CostEvolutiveRead } from '../CostEvolutive';
import { FactorPreparationEditor } from '../FactorPreparation';
import { FactorSourceLibrary } from '../FactorSources';
import { IncomeCapitalizationEditor, IncomeCapitalizationRead } from '../IncomeCapitalization';
import { IncomeDcfEditor, IncomeDcfRead } from '../IncomeDcf';
import { IncomeScenariosEditor, IncomeScenariosRead } from '../IncomeScenarios';
import { IncomeScheduleEditor, IncomeScheduleRead } from '../IncomeSchedule';
import { InvolutiveEditor, InvolutiveRead } from '../Involutive';
import type { ScenarioReferenceLog } from '../useScenarioReferences';
import { InferenceScopeEditor } from '../InferenceScope';
import { ModelSearchConfigEditor } from '../ModelSearchConfig';
import { ModelSearchRun } from '../ModelSearchRun';
import { RetransformationEditor } from '../Retransformation';
import { runtimeTransforms as transforms } from '../transform-labels';
import type { StepProps } from './shared/step-props';
import { PublishedFields } from '../PublishedFields';

/** Etapa Modelos: escopo de inferência, retransformação, configuração e execução dos métodos. */
export function ModelsStep({
  client,
  appraisal,
  document,
  canEdit,
  dirty,
  pending,
  change,
  act,
  scenarioReferences,
  onExecuted,
}: Pick<
  StepProps,
  'client' | 'appraisal' | 'document' | 'canEdit' | 'dirty' | 'pending' | 'change' | 'act'
> & {
  /** Família de origem com que cada cenário de renda estava em dia. */
  scenarioReferences: ScenarioReferenceLog;
  /** Execução criada: a bancada a seleciona e recarrega a lista. */
  onExecuted: (executionId: string) => Promise<void>;
}) {
  const factorSources = useQuery({
    queryKey: ['factor-sources'],
    queryFn: () => client.listFactorSources(),
  });

  async function start(
    method:
      | ExecutionMethod
      | 'factor-homogenization'
      | 'factor-sanitation-preview'
      | 'factor-mean-interval',
  ) {
    await act(async () => {
      const next =
        method === 'factor-homogenization'
          ? await client.runFactorHomogenization(appraisal.id, appraisal.revision)
          : method === 'factor-sanitation-preview'
            ? await client.runFactorSanitationPreview(
                appraisal.id,
                appraisal.revision,
                factorSanitationPreviewSelection,
              )
            : method === 'factor-mean-interval'
              ? await client.runFactorMeanInterval(
                  appraisal.id,
                  appraisal.revision,
                  factorMeanIntervalSelection,
                )
              : await client.runMethod(appraisal.id, method, appraisal.revision);
      await onExecuted(next.id);
    });
  }

  return (
    <>
      <InferenceScopeEditor
        scope={document.inferenceScope}
        activeIds={document.sample.filter(row => !row.excluded).map(row => row.id)}
        disabled={!canEdit}
        onChange={inferenceScope => change({ inferenceScope })}
        onRemove={() => change({}, 'inferenceScope')}
      />
      <RetransformationEditor
        value={document.retransformation}
        dependentTransformation={document.dependentTransformation}
        disabled={!canEdit}
        onChange={retransformation => change({ retransformation })}
        onRemove={() => change({}, 'retransformation')}
      />
      <ModelSearchConfigEditor
        value={document.modelSearch}
        dependentTransformation={document.dependentTransformation}
        regressors={document.independentVariables.map(key => ({
          key,
          label: document.variables.find(v => v.key === key)?.label ?? key,
        }))}
        disabled={!canEdit}
        onChange={modelSearch => change({ modelSearch })}
        onRemove={() => change({}, 'modelSearch')}
      />
      <section className="runtime-card">
        <h2>Configuração do modelo</h2>
        {document.searchSelection && (
          <p className="runtime-variables-lead">
            Modelo escolhido na busca {document.searchSelection.executionId} (candidato{' '}
            {document.searchSelection.candidateHash.slice(0, 12)}, {document.searchSelection.criterion.metric}{' '}
            = {formatNumeric(document.searchSelection.criterion.value, 4)}).
            Alterar o modelo retira o vínculo com a busca ao confirmar.
          </p>
        )}
        <div className="runtime-form-grid">
          <label>
            Transformação de Y
            <select
              disabled={!canEdit}
              value={document.dependentTransformation}
              onChange={e => change({ dependentTransformation: e.target.value })}
            >
              {transforms.map(t => (
                <option key={t.key} value={t.key}>
                  {t.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            Confiança
            <select
              disabled={!canEdit}
              value={document.confidenceLevel}
              onChange={e => change({ confidenceLevel: Number(e.target.value) })}
            >
              <option value={0.8}>80%</option>
              <option value={0.9}>90%</option>
              <option value={0.95}>95%</option>
            </select>
          </label>
          {document.independentVariables.map(key => (
            <label key={key}>
              {document.variables.find(v => v.key === key)?.label}
              <select
                disabled={!canEdit}
                value={document.transformations[key] ?? 'identity'}
                onChange={e =>
                  change({
                    transformations: { ...document.transformations, [key]: e.target.value },
                  })
                }
              >
                {transforms.map(t => (
                  <option key={t.key} value={t.key}>
                    {t.label}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        <div className="runtime-actions">
          <button
            id="journey-run-regression"
            className="primary"
            disabled={!canEdit || dirty || pending}
            onClick={() => start('regression')}
          >
            Executar regressão
          </button>
          <ModelSearchRun
            client={client}
            appraisalId={appraisal.id}
            revision={appraisal.revision}
            disabled={!canEdit || dirty || pending}
            act={act}
            onExecuted={onExecuted}
          />
        </div>
        <label>
          Justificativa da escolha do método e do procedimento (NBR 14653-2, 10.1 g)
          <textarea
            disabled={!canEdit}
            value={document.methodJustification ?? ''}
            onChange={e => change({ methodJustification: e.target.value || undefined })}
          />
        </label>
        <details>
          <summary>Tratamento por fatores</summary>
          <p>
            Preços, atributos e natureza dos dados vêm da amostra auditada. Cada fator cita uma
            versão congelada de fonte; o núcleo verifica domínio, contexto, período e revisão.
            A preparação não homogeneíza nem produz estimativa adotável.
          </p>
          <FactorSourceLibrary
            client={client}
            appraisalId={appraisal.id}
            evidence={appraisal.document.evidence ?? []}
            disabled={!canEdit}
          />
          <FactorPreparationEditor
            document={document}
            sources={verifiedRecords(factorSources.data ?? [])}
            disabled={!canEdit}
            onChange={factorPreparation => change({ factorPreparation })}
            onRemove={() => change({ factorPreparation: undefined })}
          />
          {document.factors && !document.factorPreparation && (
            <details>
              <summary>Configuração histórica de fatores (somente leitura)</summary>
              <PublishedFields
                caption="Configuração histórica de fatores"
                value={document.factors}
              />
            </details>
          )}
          <button
            id="journey-run-factors"
            disabled={
              !canEdit || dirty || pending || (!document.factors && !document.factorPreparation)
            }
            onClick={() => start('factors')}
          >
            {document.factorPreparation ? 'Preparar fatores' : 'Executar fatores'}
          </button>
          {document.factorPreparation && (
            <button
              disabled={!canEdit || dirty || pending}
              onClick={() => start('factor-homogenization')}
            >
              Homogeneizar fatores
            </button>
          )}
          {document.factorPreparation && (
            <button
              disabled={!canEdit || dirty || pending}
              title="Critério chauvenet-candidate 1.0.0; a amostra não é alterada."
              onClick={() => start('factor-sanitation-preview')}
            >
              Prévia de Chauvenet
            </button>
          )}
          {document.factorPreparation && (
            <button
              disabled={!canEdit || dirty || pending}
              title="Família student-mean-ic80-candidate 1.0.0; evidência sem adoção."
              onClick={() => start('factor-mean-interval')}
            >
              IC80 da média
            </button>
          )}
        </details>
      </section>
      <section className="runtime-card">
        <h2>Renda</h2>
        <IncomeScheduleEditor
          key={`${appraisal.id}:${appraisal.revision}`}
          value={document.incomeSchedule}
          document={document}
          disabled={!canEdit}
          onChange={incomeSchedule => change({ incomeSchedule })}
          onRemove={() => change({}, 'incomeSchedule')}
        />
        <IncomeScheduleRead client={client} appraisal={appraisal} dirty={dirty} />
        <IncomeCapitalizationEditor
          key={`capitalization:${appraisal.id}:${appraisal.revision}`}
          value={document.incomeCapitalization}
          document={document}
          disabled={!canEdit}
          onChange={incomeCapitalization => change({ incomeCapitalization })}
          onRemove={() => change({}, 'incomeCapitalization')}
        />
        <IncomeCapitalizationRead client={client} appraisal={appraisal} dirty={dirty} />
        <IncomeDcfEditor
          key={`dcf:${appraisal.id}:${appraisal.revision}`}
          value={document.incomeDcf}
          document={document}
          disabled={!canEdit}
          onChange={incomeDcf => change({ incomeDcf })}
          onRemove={() => change({}, 'incomeDcf')}
        />
        <IncomeDcfRead client={client} appraisal={appraisal} dirty={dirty} />
      </section>
      <section className="runtime-card">
        <h2>Involutivo</h2>
        <InvolutiveEditor
          key={`involutive:${appraisal.id}:${appraisal.revision}`}
          value={document.involutive}
          document={document}
          disabled={!canEdit}
          onChange={involutive => change({ involutive })}
          onRemove={() => change({}, 'involutive')}
        />
        <InvolutiveRead client={client} appraisal={appraisal} dirty={dirty} />
      </section>
      <section className="runtime-card">
        <h2>Cenários de renda</h2>
        <IncomeScenariosEditor
          key={`scenarios:${appraisal.id}:${appraisal.revision}`}
          value={document.incomeScenarios}
          document={document}
          references={scenarioReferences}
          disabled={!canEdit}
          onChange={incomeScenarios => change({ incomeScenarios })}
          onRemove={() => change({}, 'incomeScenarios')}
        />
        <IncomeScenariosRead client={client} appraisal={appraisal} dirty={dirty} />
      </section>
      <section className="runtime-card">
        <h2>Custo</h2>
        <CostCompositionEditor
          key={`cost:${appraisal.id}:${appraisal.revision}`}
          value={document.costComposition}
          document={document}
          client={client}
          disabled={!canEdit}
          onChange={costComposition => change({ costComposition })}
          onRemove={() => change({}, 'costComposition')}
        />
        <CostReproductionRead client={client} appraisal={appraisal} dirty={dirty} />
        <CostDepreciationEditor
          key={`depreciation:${appraisal.id}:${appraisal.revision}`}
          value={document.costDepreciation}
          document={document}
          disabled={!canEdit}
          onChange={costDepreciation => change({ costDepreciation })}
          onRemove={() => change({}, 'costDepreciation')}
        />
        <CostReeditionRead client={client} appraisal={appraisal} dirty={dirty} />
      </section>
      <section className="runtime-card">
        <h2>Método evolutivo</h2>
        <CostEvolutiveEditor
          key={`evolutive:${appraisal.id}:${appraisal.revision}`}
          value={document.costEvolutive}
          document={document}
          client={client}
          disabled={!canEdit}
          onChange={costEvolutive => change({ costEvolutive })}
          onRemove={() => change({}, 'costEvolutive')}
        />
        <CostEvolutiveRead client={client} appraisal={appraisal} dirty={dirty} />
      </section>
    </>
  );
}
