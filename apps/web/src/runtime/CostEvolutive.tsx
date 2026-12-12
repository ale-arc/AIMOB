/**
 * Método evolutivo (C3): VI = (VT + CB) × FC por cenário. O terreno vem de decisão adotada nesta
 * base ou de laudo externo; as benfeitorias, da composição e da depreciação do caso ou próprias
 * do cenário. O evolutivo vai no documento e é selado com a revisão; o valor é consultado sobre
 * a revisão confirmada.
 */
import { useQuery } from '@tanstack/react-query';
import type {
  CostEvolutive,
  EvolutiveFactor,
  EvolutiveFactorNature,
  EvolutiveLand,
  EvolutiveReport,
  EvolutiveScenario,
  EvolutiveScenarioResult,
  EvolutiveTarget,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';
import { CostCompositionEditor } from './CostComposition';
import { CostDepreciationEditor } from './CostDepreciation';
import { DeclarationFields, EvidenceChoices, FoundationItemFields, PriceField } from './CostFields';
import {
  changedPremiseLabels,
  evolutiveAdoptionLabels,
  evolutiveFramingLabels,
  evolutiveRefusalLabels,
  factorNatureLabels,
  foundationTopicLabels,
  newCostEvolutive,
  newExternalLand,
  newInternalLand,
  nextScenario,
  ownImprovements,
  withEvidence,
  withFactorAmount,
  withFactorNature,
} from './cost-evolutive';
import { DocxExport } from './DocxExport';
import { EvolutiveLandFields, LandSourceChooser } from './EvolutiveLandFields';
import { TextField, type Evidence } from './IncomeFields';
import { formatExact } from './income-schedule';
import { replaceAt, withoutAt } from './lists';
import { ScenarioChoiceFields, type ScenarioChoice } from './ScenarioChoiceFields';

const targetFields = [
  ['propertyIdentification', 'Identificação do imóvel'],
  ['evaluatedRight', 'Direito avaliado'],
  ['condition', 'Condição'],
  ['purpose', 'Finalidade'],
] as const;

function TargetFields({
  value,
  evidence,
  onChange,
}: {
  value: EvolutiveTarget;
  evidence: readonly Evidence[];
  onChange: (value: EvolutiveTarget) => void;
}) {
  return (
    <fieldset aria-label="Avaliando">
      <legend>Avaliando</legend>
      {targetFields.map(([field, legend]) => (
        <DeclarationFields
          key={field}
          legend={legend}
          value={value[field]}
          evidence={evidence}
          onChange={next => onChange({ ...value, [field]: next })}
        />
      ))}
      <PriceField
        label="Área do avaliando (m²)"
        value={value.area}
        onChange={area => onChange({ ...value, area })}
      />
    </fieldset>
  );
}

function FactorFields({
  factor,
  baseDate,
  evidence,
  onChange,
}: {
  factor: EvolutiveFactor;
  baseDate: string;
  evidence: readonly Evidence[];
  onChange: (factor: EvolutiveFactor) => void;
}) {
  const { study } = factor;
  return (
    <fieldset aria-label="Fator de comercialização">
      <legend>Fator de comercialização FC</legend>
      <label>
        Natureza do fator
        <select
          value={factor.nature}
          onChange={event =>
            onChange(withFactorNature(factor, event.target.value as EvolutiveFactorNature, baseDate))
          }
        >
          {Object.entries(factorNatureLabels).map(([nature, label]) => (
            <option key={nature} value={nature}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <PriceField
        label="Valor do fator"
        value={factor.amount}
        onChange={amount => onChange(withFactorAmount(factor, amount))}
      />
      <TextField
        label="Justificativa do fator"
        value={factor.statement}
        multiline
        onChange={statement => onChange({ ...factor, statement })}
      />
      <EvidenceChoices
        cited={factor.evidenceIds ?? []}
        evidence={evidence}
        onChange={ids => onChange(withEvidence(factor, ids))}
      />
      {study && (
        <fieldset aria-label="Estudo do fator">
          <legend>Estudo de mercado do fator (o resultado é o próprio FC)</legend>
          {study.baseDate !== baseDate && (
            <p role="alert">
              O estudo é de {study.baseDate} e o caso de {baseDate}.{' '}
              <button type="button" onClick={() => onChange({ ...factor, study: { ...study, baseDate } })}>
                Adotar a data-base do caso no estudo
              </button>
            </p>
          )}
          {(
            [
              ['market', 'Mercado estudado'],
              ['data', 'Dados do estudo'],
              ['method', 'Método do estudo'],
              ['limits', 'Limites do estudo'],
            ] as const
          ).map(([field, label]) => (
            <TextField
              key={field}
              label={label}
              value={study[field]}
              onChange={next => onChange({ ...factor, study: { ...study, [field]: next } })}
            />
          ))}
          <DeclarationFields
            legend="Autoria do estudo"
            value={study.author}
            evidence={evidence}
            onChange={author => onChange({ ...factor, study: { ...study, author } })}
          />
          <EvidenceChoices
            cited={study.evidenceIds ?? []}
            evidence={evidence}
            onChange={ids => onChange({ ...factor, study: withEvidence(study, ids) })}
          />
        </fieldset>
      )}
    </fieldset>
  );
}

/** Benfeitorias do caso ou próprias do cenário, editadas com os editores da C1 e da C2. */
function ImprovementsFields({
  value,
  document,
  client,
  disabled,
  onChange,
}: {
  value: EvolutiveScenario['improvements'];
  document: RuntimeDocument;
  client: AimobClient;
  disabled: boolean;
  onChange: (value: EvolutiveScenario['improvements']) => void;
}) {
  const backToCase = () => onChange({ kind: 'case' });
  return (
    <>
      <label>
        Benfeitorias
        <select
          value={value.kind}
          onChange={event => (event.target.value === 'own' ? onChange(ownImprovements(document)) : backToCase())}
        >
          <option value="case">As do caso</option>
          <option value="own">Próprias deste cenário</option>
        </select>
      </label>
      {value.kind === 'case' && !(document.costComposition && document.costDepreciation) && (
        <p role="alert">Declare a composição do custo e a depreciação do caso, ou use benfeitorias próprias.</p>
      )}
      {value.kind === 'own' && (
        <details>
          <summary>Composição e depreciação próprias</summary>
          <CostCompositionEditor
            value={value.composition}
            document={document}
            client={client}
            disabled={disabled}
            onChange={composition => onChange({ ...value, composition })}
            onRemove={backToCase}
          />
          <CostDepreciationEditor
            value={value.depreciation}
            document={{ ...document, costComposition: value.composition }}
            disabled={disabled}
            onChange={depreciation => onChange({ ...value, depreciation })}
            onRemove={backToCase}
          />
        </details>
      )}
    </>
  );
}

function ScenarioFields({
  scenario,
  reference,
  lands,
  document,
  client,
  disabled,
  onChange,
  onRemove,
}: {
  scenario: EvolutiveScenario;
  reference: boolean;
  lands: readonly EvolutiveLand[];
  document: RuntimeDocument;
  client: AimobClient;
  disabled: boolean;
  onChange: (scenario: EvolutiveScenario) => void;
  /** Ausente no único cenário do caso. */
  onRemove?: (() => void) | undefined;
}) {
  const evidence = document.evidence ?? [];
  const update = (patch: Partial<EvolutiveScenario>) => onChange({ ...scenario, ...patch });
  const { foundation } = scenario;
  return (
    <fieldset aria-label={`Cenário ${scenario.id}`}>
      <legend>
        Cenário {scenario.id}
        {reference && ' (referência da comparação)'}
      </legend>
      <TextField label="Nome do cenário" value={scenario.name} onChange={name => update({ name })} />
      <TextField
        label="Justificativa do cenário"
        value={scenario.justification}
        multiline
        onChange={justification => update({ justification })}
      />
      <label>
        Terreno
        <select value={scenario.landId} onChange={event => update({ landId: event.target.value })}>
          {lands.map(land => (
            <option key={land.id} value={land.id}>
              {land.designation || land.id}
            </option>
          ))}
        </select>
      </label>
      <ImprovementsFields
        value={scenario.improvements}
        document={document}
        client={client}
        disabled={disabled}
        onChange={improvements => update({ improvements })}
      />
      <FactorFields
        factor={scenario.commercialFactor}
        baseDate={document.baseDate}
        evidence={evidence}
        onChange={commercialFactor => update({ commercialFactor })}
      />
      <fieldset aria-label="Fundamentação do cenário">
        <legend>Fundamentação (Tabelas 10/11)</legend>
        {foundation.items.map((item, index) => (
          <FoundationItemFields
            key={item.item}
            item={item}
            topic={foundationTopicLabels[item.item]}
            onChange={next =>
              update({ foundation: { ...foundation, items: replaceAt(foundation.items, index, next) } })
            }
          />
        ))}
        <DeclarationFields
          legend="Laudo completo"
          value={foundation.completeReport}
          evidence={evidence}
          onChange={completeReport => update({ foundation: { ...foundation, completeReport } })}
        />
        <DeclarationFields
          legend="Revisão do não enquadramento"
          value={foundation.nonFramingReview}
          evidence={evidence}
          onChange={nonFramingReview => update({ foundation: { ...foundation, nonFramingReview } })}
        />
      </fieldset>
      {onRemove && (
        <button type="button" onClick={onRemove}>
          Retirar cenário
        </button>
      )}
    </fieldset>
  );
}

/** Editor do evolutivo no rascunho do caso; começa pela fonte do terreno. */
export function CostEvolutiveEditor({
  value,
  document,
  client,
  disabled,
  onChange,
  onRemove,
}: {
  value: CostEvolutive | undefined;
  document: RuntimeDocument;
  client: AimobClient;
  disabled: boolean;
  onChange: (value: CostEvolutive) => void;
  onRemove: () => void;
}) {
  const lands = value?.lands ?? [];
  const addLand = (land: EvolutiveLand) =>
    onChange(value ? { ...value, lands: [...lands, land] } : newCostEvolutive(land));
  const chooser = (
    <LandSourceChooser
      client={client}
      onExternal={() => addLand(newExternalLand(lands, document.baseDate))}
      onInternal={decision => addLand(newInternalLand(lands, decision))}
    />
  );
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Método evolutivo">
        <legend>Valor do imóvel pelo evolutivo: (terreno + benfeitorias) × fator</legend>
        <p>Comece pela fonte do terreno.</p>
        {chooser}
      </fieldset>
    );
  }
  const evidence = document.evidence ?? [];
  const update = (patch: Partial<CostEvolutive>) => onChange({ ...value, ...patch });
  const setChoice = (choice: ScenarioChoice<string> | undefined) => {
    const { choice: _, ...rest } = value;
    if (!choice) return onChange(rest);
    const { scenario, ...declared } = choice;
    onChange({ ...rest, choice: { scenarioId: scenario, ...declared } });
  };
  const removeScenario = (index: number) => {
    const { choice, ...rest } = value;
    const kept = choice && choice.scenarioId !== value.scenarios[index]?.id ? { choice } : {};
    onChange({ ...rest, ...kept, scenarios: withoutAt(value.scenarios, index) });
  };
  const choice = value.choice && { ...value.choice, scenario: value.choice.scenarioId };
  return (
    <fieldset disabled={disabled} aria-label="Método evolutivo">
      <legend>Valor do imóvel pelo evolutivo: (terreno + benfeitorias) × fator</legend>
      <TargetFields value={value.target} evidence={evidence} onChange={target => update({ target })} />
      <h3>Terreno</h3>
      {lands.map((land, index) => (
        <EvolutiveLandFields
          key={land.id}
          land={land}
          baseDate={document.baseDate}
          evidence={evidence}
          onChange={next => update({ lands: replaceAt(lands, index, next) })}
          onRemove={
            value.scenarios.some(scenario => scenario.landId === land.id)
              ? undefined
              : () => update({ lands: withoutAt(lands, index) })
          }
        />
      ))}
      {chooser}
      <h3>Cenários</h3>
      <p>Cada cenário muda ao menos uma premissa do primeiro. Cenários não são combinados em média.</p>
      {value.scenarios.map((scenario, index) => (
        <ScenarioFields
          key={scenario.id}
          scenario={scenario}
          reference={index === 0}
          lands={lands}
          document={document}
          client={client}
          disabled={disabled}
          onChange={next => update({ scenarios: replaceAt(value.scenarios, index, next) })}
          onRemove={value.scenarios.length > 1 ? () => removeScenario(index) : undefined}
        />
      ))}
      <button type="button" onClick={() => update({ scenarios: [...value.scenarios, nextScenario(value)] })}>
        Acrescentar cenário
      </button>
      <ScenarioChoiceFields
        options={value.scenarios.map(({ id, name }) => ({ id, label: name || id }))}
        choice={choice}
        onChange={setChoice}
      />
      <button type="button" onClick={onRemove}>
        Retirar evolutivo
      </button>
    </fieldset>
  );
}

const money = (amount: { display2: string } | null) => (amount ? formatExact(amount.display2) : 'indisponível');

function comparison(scenario: EvolutiveScenarioResult, reference: boolean) {
  if (reference) return 'Não se aplica: é a referência';
  const changed = scenario.changedPremises.map(item => changedPremiseLabels[item]).join(', ');
  return `${money(scenario.differenceFromReference)} (muda ${changed})`;
}

function ScenarioFoundation({ scenario }: { scenario: EvolutiveScenarioResult }) {
  const { table11 } = scenario.foundation;
  return (
    <>
      <p>
        {scenario.name}, Tabela 11: {evolutiveFramingLabels[table11.state]}
        {table11.candidateGrade && `, grau candidato ${table11.candidateGrade}`}
        {table11.declaredTotalPoints !== null && ` (${table11.declaredTotalPoints} pontos declarados)`}. Nível
        proposto não é grau qualificado.
      </p>
      {scenario.pendingPremises.length > 0 && (
        <p>
          {scenario.name}, premissas pendentes: {scenario.pendingPremises.join(', ')}.
        </p>
      )}
      <div role="list" aria-label={`Recusas de ${scenario.name}`}>
        {scenario.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            {scenario.name}: {evolutiveRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </>
  );
}

/** Análise do evolutivo de uma revisão selada, como o laudo a transcreve. */
export function CostEvolutiveView({ report }: { report: EvolutiveReport }) {
  const { scenarios, adoption } = report.analysis;
  const chosen = scenarios.find(scenario => scenario.id === adoption.choice?.scenarioId);
  return (
    <section className="runtime-card" aria-label="Análise do evolutivo">
      <h3>Valor do imóvel pelo evolutivo</h3>
      <div className="runtime-table-wrap">
        <table>
          <caption>Cenários do evolutivo (R$)</caption>
          <thead>
            <tr>
              <th scope="col">Cenário</th>
              <th scope="col">Terreno VT</th>
              <th scope="col">Reedição CB</th>
              <th scope="col">VT + CB</th>
              <th scope="col">Fator FC</th>
              <th scope="col">Valor VI</th>
              <th scope="col">Diferença para a referência</th>
            </tr>
          </thead>
          <tbody>
            {scenarios.map((scenario, index) => (
              <tr key={scenario.id}>
                <th scope="row">{scenario.name}</th>
                <td>
                  {money(scenario.landValue)} ({scenario.landDesignation})
                </td>
                <td>{money(scenario.reeditionValue)}</td>
                <td>{money(scenario.base)}</td>
                <td>
                  {scenario.commercialFactor ? formatExact(scenario.commercialFactor) : 'indisponível'} (
                  {factorNatureLabels[scenario.factorNature].toLowerCase()})
                </td>
                <td>
                  <strong>{money(scenario.value)}</strong>
                </td>
                <td>{comparison(scenario, index === 0)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {scenarios.map(scenario => (
        <ScenarioFoundation key={scenario.id} scenario={scenario} />
      ))}
      {adoption.choice && (
        <p>
          Escolha: {chosen?.name ?? adoption.choice.scenarioId} ({money(adoption.chosenValue)}), por{' '}
          {adoption.choice.professionalName} ({adoption.choice.professionalRegistration}).
        </p>
      )}
      <div role="list" aria-label="Recusas de adoção do evolutivo">
        {adoption.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {evolutiveAdoptionLabels[refusal]}.
          </p>
        ))}
      </div>
      <p>
        Revisão {report.revision}; documento <code>{report.documentHash.slice(0, 12)}</code>; resultado{' '}
        <code>{report.resultHash.slice(0, 12)}</code>;{' '}
        {report.state === 'adoption_record' ? 'registro de adoção' : 'minuta de evidência'}.
      </p>
    </section>
  );
}

/** Consulta explícita do evolutivo da revisão confirmada e exportação do laudo; nada é gravado. */
export function CostEvolutiveRead({
  client,
  appraisal,
  dirty,
}: {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  dirty: boolean;
}) {
  const [requested, setRequested] = useState(false);
  const query = useQuery({
    queryKey: ['cost-evolutive', appraisal.id, appraisal.revision],
    queryFn: () => client.costEvolutive(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.costEvolutive) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Calcular o evolutivo da revisão {appraisal.revision}
      </button>{' '}
      <DocxExport
        label="Exportar o laudo do evolutivo (DOCX)"
        exported="Laudo do evolutivo exportado"
        run={() => client.exportCostEvolutiveDocx(appraisal.id, appraisal.revision)}
      />
      {dirty && <p>Há alterações não confirmadas; o evolutivo usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <CostEvolutiveView report={query.data} />}
    </>
  );
}
