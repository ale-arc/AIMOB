import { useQuery } from '@tanstack/react-query';
import type {
  EconomicNatureKind,
  IncomeScenarioChoice,
  IncomeScenarioDimension,
  IncomeScenarioFamily,
  IncomeScenarioPremises,
  IncomeScenarioReport,
  IncomeScenarios,
  IncomeSensitivity,
  RuntimeAppraisal,
  RuntimeDocument,
  ScenarioDifference,
  ScenarioPublished,
} from '@aimob/contracts';
import { useState, type ReactNode } from 'react';
import type { AimobClient } from './api';
import { IncomeCapitalizationEditor } from './IncomeCapitalization';
import { IncomeDcfEditor } from './IncomeDcf';
import { DocxExport } from './DocxExport';
import { SourceFields, TextField } from './IncomeFields';
import { IncomeScheduleEditor } from './IncomeSchedule';
import { InvolutiveEditor } from './Involutive';
import {
  OutdatedMark,
  OutdatedNotice,
  ReadoptedNotice,
  ScenarioDifferences,
} from './ScenarioAlignment';
import { ScenarioChoiceFields } from './ScenarioChoiceFields';
import {
  adoptionRefusalLabels,
  copyPremises,
  declaredFamilies,
  declaredPremises,
  dimensionLabels,
  familyDimensions,
  familyLabels,
  natureLabels,
  newIncomeScenarios,
  nextSensitivityId,
  roleLabels,
} from './income-scenarios';
import { formatExact } from './income-schedule';
import {
  nextReferences,
  outdatedScenarios,
  pendingReadoptions,
  readopt,
  sensitivitySlot,
  undoReadoption,
  type Outdated,
  type ScenarioSlot,
} from './scenario-alignment';
import { useRetirements } from './useRetirements';
import type { ScenarioReferenceLog } from './useScenarioReferences';

type EditorProps = {
  value: IncomeScenarios | undefined;
  document: RuntimeDocument;
  /** Família de origem com que cada cenário estava em dia. */
  references: ScenarioReferenceLog;
  disabled: boolean;
  onChange: (value: IncomeScenarios) => void;
  onRemove: () => void;
};

/**
 * Premissas completas de um cenário ou de uma sensibilidade, editadas com o editor da própria
 * família. "Retirar" no editor da família volta às premissas do base.
 */
function PremisesEditor({
  premises,
  base,
  document,
  disabled,
  onChange,
}: {
  premises: IncomeScenarioPremises;
  base: IncomeScenarioPremises;
  document: RuntimeDocument;
  disabled: boolean;
  /** `replaced` diz que as premissas foram trocadas por inteiro, não editadas campo a campo. */
  onChange: (premises: IncomeScenarioPremises, replaced?: boolean) => void;
}) {
  const reset = () => onChange(copyPremises(base), true);
  switch (premises.family) {
    case 'capitalization':
      return (
        <IncomeCapitalizationEditor
          value={premises.capitalization}
          document={document}
          disabled={disabled}
          onChange={capitalization => onChange({ ...premises, capitalization })}
          onRemove={reset}
        />
      );
    case 'dcf':
      return (
        <>
          <IncomeScheduleEditor
            value={premises.schedule}
            document={document}
            disabled={disabled}
            onChange={schedule => onChange({ ...premises, schedule })}
            onRemove={reset}
          />
          <IncomeDcfEditor
            value={premises.dcf}
            document={{ ...document, incomeSchedule: premises.schedule }}
            disabled={disabled}
            onChange={dcf => onChange({ ...premises, dcf })}
            onRemove={reset}
          />
        </>
      );
    case 'involutive':
      return (
        <InvolutiveEditor
          value={premises.involutive}
          document={document}
          disabled={disabled}
          onChange={involutive => onChange({ ...premises, involutive })}
          onRemove={reset}
        />
      );
  }
}

function SensitivityFields({
  sensitivity,
  family,
  base,
  document,
  disabled,
  alignment,
  replacements,
  onChange,
  onRemove,
}: {
  sensitivity: IncomeSensitivity;
  family: IncomeScenarioFamily;
  base: IncomeScenarioPremises;
  document: RuntimeDocument;
  disabled: boolean;
  /** Marca e desfazer do acompanhamento da família de origem. */
  alignment: ReactNode;
  replacements: number;
  onChange: (sensitivity: IncomeSensitivity, replaced?: boolean) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Sensibilidade ${sensitivity.id}`}>
      <legend>Sensibilidade {sensitivity.id}</legend>
      {alignment}
      <label>
        Dimensão
        <select
          value={sensitivity.dimension}
          onChange={event =>
            onChange({ ...sensitivity, dimension: event.target.value as IncomeScenarioDimension })
          }
        >
          {familyDimensions[family].map(dimension => (
            <option key={dimension} value={dimension}>
              {dimensionLabels[dimension]}
            </option>
          ))}
        </select>
      </label>
      <TextField
        label="Justificativa da faixa"
        value={sensitivity.justification}
        multiline
        onChange={justification => onChange({ ...sensitivity, justification })}
      />
      <details>
        <summary>Premissas da sensibilidade (altere só a dimensão escolhida)</summary>
        <PremisesEditor
          key={replacements}
          premises={sensitivity.premises}
          base={base}
          document={document}
          disabled={disabled}
          onChange={(premises, replaced) => onChange({ ...sensitivity, premises }, replaced)}
        />
      </details>
      <ScenarioDifferences
        name={`sensibilidade ${sensitivity.id}`}
        base={base}
        premises={sensitivity.premises}
      />
      <button type="button" onClick={onRemove}>
        Retirar sensibilidade
      </button>
    </fieldset>
  );
}

/**
 * Cenários base, adverso e favorável de uma família já declarada no caso, sensibilidades
 * individuais e a escolha justificada. Nenhum cenário recebe probabilidade.
 */
export function IncomeScenariosEditor({
  value,
  document,
  references,
  disabled,
  onChange,
  onRemove,
}: EditorProps) {
  const [readoptions, recordEmitted] = useRetirements<IncomeScenarios, Outdated>(value);
  // Os editores das famílias guardam texto em edição: premissas trocadas por inteiro os remontam.
  const [replacements, setReplacements] = useState(0);
  const families = declaredFamilies(document);
  const [family, setFamily] = useState<IncomeScenarioFamily | undefined>(families[0]);
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Cenários da renda">
        <legend>Cenários da renda e do involutivo</legend>
        {families.length === 0 ? (
          <p>Declare antes a capitalização, o fluxo descontado ou o involutivo do caso.</p>
        ) : (
          <>
            <label>
              Família
              <select
                value={family}
                onChange={event => setFamily(event.target.value as IncomeScenarioFamily)}
              >
                {families.map(item => (
                  <option key={item} value={item}>
                    {familyLabels[item]}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              onClick={() => {
                const scenarios = family && newIncomeScenarios(document, family);
                const declared = scenarios && declaredPremises(document, scenarios.family);
                if (!scenarios || !declared) return;
                references.record(scenarios, nextReferences(scenarios, declared, new Map()));
                onChange(scenarios);
              }}
            >
              Declarar cenários
            </button>
          </>
        )}
      </fieldset>
    );
  }
  const base = declaredPremises(document, value.family);
  const evidence = document.evidence ?? [];
  const current = references.of(value);
  const outdated = base ? outdatedScenarios(value, base, current) : [];
  const emit = (next: IncomeScenarios, pending = readoptions, from = current) => {
    references.record(next, base ? nextReferences(next, base, from) : from);
    recordEmitted(next, pendingReadoptions(next, pending));
    onChange(next);
  };
  const replace = (...change: Parameters<typeof emit>) => {
    setReplacements(count => count + 1);
    emit(...change);
  };
  const update = (patch: Partial<IncomeScenarios>, replaced = false) =>
    (replaced ? replace : emit)({ ...value, ...patch });
  const readoptBase = (items: readonly Outdated[]) =>
    replace(readopt(value, items), [...readoptions, ...items]);
  const undo = (item: Outdated) =>
    replace(
      undoReadoption(value, item),
      readoptions.filter(other => other !== item),
      new Map(current).set(item.slot, item.reference),
    );
  const alignment = (slot: ScenarioSlot) => {
    const behind = outdated.find(item => item.slot === slot);
    const done = readoptions.find(item => item.slot === slot);
    return (
      <>
        {behind && <OutdatedMark outdated={behind} onReadopt={() => readoptBase([behind])} />}
        {done && <ReadoptedNotice item={done} onUndo={() => undo(done)} />}
      </>
    );
  };
  const setChoice = (choice: IncomeScenarioChoice | undefined) => {
    const { choice: _, ...rest } = value;
    emit(choice ? { ...rest, choice } : rest);
  };
  const setSensitivity = (index: number, sensitivity: IncomeSensitivity, replaced?: boolean) =>
    update(
      {
        sensitivities: value.sensitivities.map((item, at) => (at === index ? sensitivity : item)),
      },
      replaced,
    );
  return (
    <fieldset disabled={disabled} aria-label="Cenários da renda">
      <legend>Cenários da renda e do involutivo — {familyLabels[value.family]}</legend>
      <p>
        Cenários determinísticos: não expressam probabilidade de ocorrência e não são combinados em
        média.
      </p>
      {!base && (
        <p role="alert">
          A família dos cenários não está declarada no caso; declare-a ou retire os cenários.
        </p>
      )}
      <OutdatedNotice outdated={outdated} onReadopt={() => readoptBase(outdated)} />
      <fieldset aria-label="Natureza econômica">
        <legend>Natureza econômica do objeto</legend>
        <label>
          Natureza
          <select
            value={value.economicNature.kind}
            onChange={event =>
              update({
                economicNature: {
                  ...value.economicNature,
                  kind: event.target.value as EconomicNatureKind,
                },
              })
            }
          >
            {(Object.keys(natureLabels) as EconomicNatureKind[]).map(kind => (
              <option key={kind} value={kind}>
                {natureLabels[kind]}
              </option>
            ))}
          </select>
        </label>
        <SourceFields
          legend="Fonte da natureza econômica"
          source={value.economicNature.source}
          evidence={evidence}
          onChange={source => update({ economicNature: { ...value.economicNature, source } })}
        />
      </fieldset>
      <fieldset aria-label="Cenário base">
        <legend>Cenário base: a declaração da família no caso</legend>
        <TextField
          label="Nome do base"
          value={value.base.name}
          onChange={name => update({ base: { ...value.base, name } })}
        />
        <TextField
          label="Justificativa do base"
          value={value.base.justification}
          multiline
          onChange={justification => update({ base: { ...value.base, justification } })}
        />
      </fieldset>
      {(['adverse', 'favorable'] as const).map(role => {
        const scenario = value[role];
        const label = roleLabels[role];
        return (
          <fieldset key={role} aria-label={`Cenário ${label.toLowerCase()}`}>
            <legend>Cenário {label.toLowerCase()}</legend>
            {alignment(role)}
            <TextField
              label={`Nome do ${label.toLowerCase()}`}
              value={scenario.name}
              onChange={name => update({ [role]: { ...scenario, name } })}
            />
            <TextField
              label={`Justificativa do ${label.toLowerCase()}`}
              value={scenario.justification}
              multiline
              onChange={justification => update({ [role]: { ...scenario, justification } })}
            />
            {base && (
              <>
                <button
                  type="button"
                  onClick={() =>
                    update({ [role]: { ...scenario, premises: copyPremises(base) } }, true)
                  }
                >
                  Partir do base ({label.toLowerCase()})
                </button>
                <details>
                  <summary>Premissas do {label.toLowerCase()}</summary>
                  <PremisesEditor
                    key={replacements}
                    premises={scenario.premises}
                    base={base}
                    document={document}
                    disabled={disabled}
                    onChange={(premises, replaced) =>
                      update({ [role]: { ...scenario, premises } }, replaced)
                    }
                  />
                </details>
                <ScenarioDifferences
                  name={`cenário ${label.toLowerCase()}`}
                  base={base}
                  premises={scenario.premises}
                />
              </>
            )}
          </fieldset>
        );
      })}
      <fieldset aria-label="Sensibilidades">
        <legend>Sensibilidades individuais</legend>
        {base &&
          value.sensitivities.map((sensitivity, index) => (
            <SensitivityFields
              key={sensitivity.id}
              sensitivity={sensitivity}
              family={value.family}
              base={base}
              document={document}
              disabled={disabled}
              alignment={alignment(sensitivitySlot(sensitivity.id))}
              replacements={replacements}
              onChange={(next, replaced) => setSensitivity(index, next, replaced)}
              onRemove={() =>
                update({ sensitivities: value.sensitivities.filter((_, at) => at !== index) })
              }
            />
          ))}
        {base && (
          <button
            type="button"
            onClick={() =>
              update({
                sensitivities: [
                  ...value.sensitivities,
                  {
                    id: nextSensitivityId(value),
                    dimension: familyDimensions[value.family][0] ?? 'rate',
                    justification: '',
                    premises: copyPremises(base),
                  },
                ],
              })
            }
          >
            Acrescentar sensibilidade
          </button>
        )}
      </fieldset>
      <ScenarioChoiceFields
        options={(['base', 'adverse', 'favorable'] as const).map(id => ({ id, label: roleLabels[id] }))}
        choice={value.choice}
        onChange={setChoice}
      />
      <button type="button" onClick={onRemove}>
        Retirar cenários
      </button>
    </fieldset>
  );
}

const shown = (value: { amount: string; display2?: string | undefined }) =>
  formatExact(value.display2 ?? value.amount);

function difference(value: ScenarioDifference | undefined) {
  if (!value) return 'Não se aplica: é o próprio cenário base';
  const sign = value.sign === null ? ' (sinal não sustentado)' : '';
  return `${shown(value)} ± ${formatExact(value.absoluteErrorBound)}${sign}`;
}

const published = (value: ScenarioPublished) =>
  `${shown(value)} ± ${formatExact(value.absoluteErrorBound)}`;

/** Análise dos cenários de uma revisão selada, como o laudo de cenários a transcreve. */
export function IncomeScenariosView({ report }: { report: IncomeScenarioReport }) {
  const { analysis } = report;
  const { adoption } = analysis;
  return (
    <section aria-label="Análise dos cenários">
      <h3>Cenários de {familyLabels[analysis.family]}</h3>
      <p>
        Natureza econômica: {natureLabels[analysis.economicNature.kind]}. Contrato
        urban-income-scenarios@{analysis.contract.version}.
      </p>
      <table aria-label="Cenários">
        <thead>
          <tr>
            <th scope="col">Cenário</th>
            <th scope="col">Valor</th>
            <th scope="col">Diferença para o base</th>
            <th scope="col">Premissas alteradas</th>
            <th scope="col">Recusas</th>
          </tr>
        </thead>
        <tbody>
          {analysis.scenarios.map(scenario => (
            <tr key={scenario.role}>
              <th scope="row">
                {roleLabels[scenario.role]}: {scenario.name}
              </th>
              <td>{published(scenario.value)}</td>
              <td>{difference(scenario.differenceFromBase)}</td>
              <td>{scenario.changedPremises.join(', ') || 'Nenhuma: são as premissas do base'}</td>
              <td>{scenario.refusals.join(', ') || 'Nenhuma'}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {analysis.sensitivities.length > 0 && (
        <table aria-label="Sensibilidades">
          <thead>
            <tr>
              <th scope="col">Sensibilidade</th>
              <th scope="col">Valor</th>
              <th scope="col">Diferença para o base</th>
              <th scope="col">Premissas alteradas</th>
            </tr>
          </thead>
          <tbody>
            {analysis.sensitivities.map(item => (
              <tr key={item.id}>
                <th scope="row">
                  {item.id} — {dimensionLabels[item.dimension]}
                </th>
                <td>{published(item.value)}</td>
                <td>{difference(item.differenceFromBase)}</td>
                <td>{item.changedPremises.join(', ')}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p>
        Dimensões examinadas:{' '}
        {analysis.examinedDimensions.map(item => dimensionLabels[item]).join(', ') || 'nenhuma'}.
        Pendentes:{' '}
        {analysis.pendingDimensions.map(item => dimensionLabels[item]).join(', ') || 'nenhuma'}.
      </p>
      {adoption.choice && (
        <p>
          Escolha: {roleLabels[adoption.choice.scenario]}
          {adoption.chosenValue ? ` (${published(adoption.chosenValue)})` : ''}, por{' '}
          {adoption.choice.professionalName} ({adoption.choice.professionalRegistration}).
        </p>
      )}
      <div role="list" aria-label="Recusas de adoção dos cenários">
        {adoption.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {adoptionRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
      <p>
        Revisão {report.revision}; documento <code>{report.documentHash.slice(0, 12)}</code>;
        resultado <code>{report.resultHash.slice(0, 12)}</code>;{' '}
        {report.state === 'adoption_record' ? 'registro de adoção' : 'minuta de evidência'}.
      </p>
    </section>
  );
}

/** Consulta explícita dos cenários da revisão confirmada e exportação do laudo de cenários. */
export function IncomeScenariosRead({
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
    queryKey: ['income-scenarios', appraisal.id, appraisal.revision],
    queryFn: () => client.incomeScenarios(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.incomeScenarios) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Analisar os cenários da revisão {appraisal.revision}
      </button>{' '}
      <DocxExport
        label="Exportar o laudo de cenários (DOCX)"
        exported="Laudo de cenários exportado"
        run={() => client.exportIncomeScenariosDocx(appraisal.id, appraisal.revision)}
      />
      {dirty && <p>Há alterações não confirmadas; a análise usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <IncomeScenariosView report={query.data} />}
    </>
  );
}
