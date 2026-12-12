import { useMutation, useQuery } from '@tanstack/react-query';
import type {
  EconomicNatureKind,
  IncomeScenarioChoice,
  IncomeScenarioDimension,
  IncomeScenarioFamily,
  IncomeScenarioPremises,
  IncomeScenarioReport,
  IncomeScenarioRole,
  IncomeScenarios,
  IncomeSensitivity,
  RuntimeAppraisal,
  RuntimeDocument,
  ScenarioDifference,
  ScenarioPublished,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';
import { IncomeCapitalizationEditor } from './IncomeCapitalization';
import { IncomeDcfEditor } from './IncomeDcf';
import { SourceFields } from './IncomeFields';
import { IncomeScheduleEditor } from './IncomeSchedule';
import { InvolutiveEditor } from './Involutive';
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

type EditorProps = {
  value: IncomeScenarios | undefined;
  document: RuntimeDocument;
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
  onChange: (premises: IncomeScenarioPremises) => void;
}) {
  const reset = () => onChange(copyPremises(base));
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

function TextField({
  label,
  value,
  multiline,
  onChange,
}: {
  label: string;
  value: string;
  multiline?: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label>
      {label}
      {multiline ? (
        <textarea value={value} onChange={event => onChange(event.target.value)} />
      ) : (
        <input value={value} onChange={event => onChange(event.target.value)} />
      )}
    </label>
  );
}

function SensitivityFields({
  sensitivity,
  family,
  base,
  document,
  disabled,
  onChange,
  onRemove,
}: {
  sensitivity: IncomeSensitivity;
  family: IncomeScenarioFamily;
  base: IncomeScenarioPremises;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (sensitivity: IncomeSensitivity) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Sensibilidade ${sensitivity.id}`}>
      <legend>Sensibilidade {sensitivity.id}</legend>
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
          premises={sensitivity.premises}
          base={base}
          document={document}
          disabled={disabled}
          onChange={premises => onChange({ ...sensitivity, premises })}
        />
      </details>
      <button type="button" onClick={onRemove}>
        Retirar sensibilidade
      </button>
    </fieldset>
  );
}

function ChoiceFields({
  choice,
  onChange,
}: {
  choice: IncomeScenarioChoice | undefined;
  onChange: (choice: IncomeScenarioChoice | undefined) => void;
}) {
  return (
    <fieldset aria-label="Escolha do cenário">
      <legend>Escolha e responsabilidade</legend>
      <label>
        Cenário escolhido
        <select
          value={choice?.scenario ?? ''}
          onChange={event => {
            const scenario = event.target.value as IncomeScenarioRole | '';
            onChange(
              scenario
                ? {
                    scenario,
                    justification: choice?.justification ?? '',
                    professionalName: choice?.professionalName ?? '',
                    professionalRegistration: choice?.professionalRegistration ?? '',
                  }
                : undefined,
            );
          }}
        >
          <option value="">Sem escolha</option>
          {(['base', 'adverse', 'favorable'] as const).map(role => (
            <option key={role} value={role}>
              {roleLabels[role]}
            </option>
          ))}
        </select>
      </label>
      {choice && (
        <>
          <TextField
            label="Justificativa da escolha"
            value={choice.justification}
            multiline
            onChange={justification => onChange({ ...choice, justification })}
          />
          <TextField
            label="Profissional responsável"
            value={choice.professionalName}
            onChange={professionalName => onChange({ ...choice, professionalName })}
          />
          <TextField
            label="Registro profissional"
            value={choice.professionalRegistration}
            onChange={professionalRegistration => onChange({ ...choice, professionalRegistration })}
          />
        </>
      )}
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
  disabled,
  onChange,
  onRemove,
}: EditorProps) {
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
                if (scenarios) onChange(scenarios);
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
  const update = (patch: Partial<IncomeScenarios>) => onChange({ ...value, ...patch });
  const setChoice = (choice: IncomeScenarioChoice | undefined) => {
    const { choice: _, ...rest } = value;
    onChange(choice ? { ...rest, choice } : rest);
  };
  const setSensitivity = (index: number, sensitivity: IncomeSensitivity) =>
    update({
      sensitivities: value.sensitivities.map((item, at) => (at === index ? sensitivity : item)),
    });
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
                  onClick={() => update({ [role]: { ...scenario, premises: copyPremises(base) } })}
                >
                  Partir do base ({label.toLowerCase()})
                </button>
                <details>
                  <summary>Premissas do {label.toLowerCase()}</summary>
                  <PremisesEditor
                    premises={scenario.premises}
                    base={base}
                    document={document}
                    disabled={disabled}
                    onChange={premises => update({ [role]: { ...scenario, premises } })}
                  />
                </details>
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
              onChange={next => setSensitivity(index, next)}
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
      <ChoiceFields choice={value.choice} onChange={setChoice} />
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
  const exported = useMutation({
    mutationFn: () => client.exportIncomeScenariosDocx(appraisal.id, appraisal.revision),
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
      <button type="button" disabled={exported.isPending} onClick={() => exported.mutate()}>
        Exportar o laudo de cenários (DOCX)
      </button>
      {dirty && <p>Há alterações não confirmadas; a análise usa a revisão confirmada.</p>}
      {exported.data?.exported && <p>Laudo de cenários exportado para {exported.data.path}.</p>}
      {exported.error && <p role="alert">{exported.error.message}</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <IncomeScenariosView report={query.data} />}
    </>
  );
}
