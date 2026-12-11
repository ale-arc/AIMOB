/**
 * Depreciação e base de reedição das benfeitorias (C2). Cada tratamento deprecia uma benfeitoria
 * ou um grupo homogêneo da composição, por coeficiente documentado (D=R−VR, P=D×d) ou pela via
 * analítica (orçamentos de recomposição). Terreno não entra. A depreciação vai no documento do
 * caso e é selada com a revisão; o custo de reedição é consultado sobre a revisão confirmada.
 */
import { useQuery } from '@tanstack/react-query';
import type {
  CostApproach,
  CostComposition,
  CostDepreciation,
  CostDepreciationMemory,
  CostDepreciationTreatment,
  CostFoundationItem,
  CostReedition,
  CostTechnicalDatum,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';
import { BudgetFields } from './CostComposition';
import { CoverageMapFields, DeclarationFields, PriceField } from './CostFields';
import {
  analyticalApproach,
  coefficientApproach,
  coefficientKindLabels,
  foundationItemLabels,
  foundationStateLabels,
  framingStateLabels,
  inclusionLabels,
  newCostDepreciation,
  newMemory,
  newRecomposition,
  newTreatment,
  reeditionRefusalLabels,
  technicalDatumLabels,
} from './cost-depreciation';
import { DecimalField, type Evidence } from './IncomeFields';
import { formatExact } from './income-schedule';

const replaceAt = <T,>(items: readonly T[], index: number, next: T) =>
  items.map((item, at) => (at === index ? next : item));
const withoutAt = <T,>(items: readonly T[], index: number) => items.filter((_, at) => at !== index);
const toggled = (items: readonly string[], id: string, on: boolean) =>
  on ? [...items, id] : items.filter(item => item !== id);

function Choices({
  label,
  options,
  chosen,
  onChange,
}: {
  label: string;
  options: readonly { id: string; label: string }[];
  chosen: readonly string[];
  onChange: (ids: string[]) => void;
}) {
  return (
    <div role="group" aria-label={label}>
      {label}:
      {options.map(option => (
        <label key={option.id}>
          <input
            type="checkbox"
            checked={chosen.includes(option.id)}
            onChange={event => onChange(toggled(chosen, option.id, event.target.checked))}
          />
          {option.label}
        </label>
      ))}
    </div>
  );
}

/** Idade ou vida útil em anos; não aplicável ao método e pendente não valem zero. */
function TechnicalDatumFields({
  legend,
  value,
  onChange,
}: {
  legend: string;
  value: CostTechnicalDatum;
  onChange: (value: CostTechnicalDatum) => void;
}) {
  return (
    <fieldset aria-label={legend}>
      <legend>{legend}</legend>
      <label>
        Situação
        <select
          value={value.state}
          onChange={event => {
            const state = event.target.value as CostTechnicalDatum['state'];
            onChange(
              state === 'declared'
                ? { state, value: '0', unit: 'years', statement: value.statement }
                : { state, statement: value.statement },
            );
          }}
        >
          {Object.entries(technicalDatumLabels).map(([state, label]) => (
            <option key={state} value={state}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {value.state === 'declared' && (
        <DecimalField label="Anos" value={value.value} onChange={next => onChange({ ...value, value: next })} />
      )}
      <label>
        Fundamento
        <input value={value.statement} onChange={event => onChange({ ...value, statement: event.target.value })} />
      </label>
    </fieldset>
  );
}

const memoryFields = [
  ['homogeneity', 'Homogeneidade do grupo'],
  ['cause', 'Causa da perda'],
  ['inspection', 'Vistoria'],
  ['condition', 'Estado de conservação'],
  ['hypotheses', 'Hipóteses'],
  ['basis', 'Fundamento da depreciação'],
] as const;

function MemoryFields({
  value,
  evidence,
  onChange,
}: {
  value: CostDepreciationMemory;
  evidence: readonly Evidence[];
  onChange: (value: CostDepreciationMemory) => void;
}) {
  return (
    <fieldset aria-label="Memória técnica">
      <legend>Memória técnica</legend>
      {memoryFields.map(([field, legend]) => (
        <DeclarationFields
          key={field}
          legend={legend}
          value={value[field]}
          evidence={evidence}
          onChange={next => onChange({ ...value, [field]: next })}
        />
      ))}
      <TechnicalDatumFields legend="Idade" value={value.age} onChange={age => onChange({ ...value, age })} />
      <TechnicalDatumFields
        legend="Vida útil"
        value={value.usefulLife}
        onChange={usefulLife => onChange({ ...value, usefulLife })}
      />
    </fieldset>
  );
}

function ApproachFields({
  approach,
  scopeKeys,
  recompositionIds,
  evidence,
  onChange,
}: {
  approach: CostApproach;
  scopeKeys: readonly string[];
  recompositionIds: readonly string[];
  evidence: readonly Evidence[];
  onChange: (approach: CostApproach) => void;
}) {
  if (approach.method === 'documented_coefficient') {
    const { residual, coefficient } = approach;
    return (
      <>
        <PriceField
          label="Valor residual VR"
          value={residual.amount}
          onChange={amount => onChange({ ...approach, residual: { ...residual, amount } })}
        />
        <DeclarationFields
          legend="Memória do residual"
          value={residual.basis}
          evidence={evidence}
          onChange={basis => onChange({ ...approach, residual: { ...residual, basis } })}
        />
        <label>
          Coeficiente
          <select
            value={coefficient.kind}
            onChange={event =>
              onChange({
                ...approach,
                coefficient: { ...coefficient, kind: event.target.value as typeof coefficient.kind },
              })
            }
          >
            {Object.entries(coefficientKindLabels).map(([kind, label]) => (
              <option key={kind} value={kind}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <PriceField
          label="Valor do coeficiente"
          value={coefficient.amount}
          onChange={amount => onChange({ ...approach, coefficient: { ...coefficient, amount } })}
        />
        <DeclarationFields
          legend="Fonte do coeficiente"
          value={coefficient.source}
          evidence={evidence}
          onChange={source => onChange({ ...approach, coefficient: { ...coefficient, source } })}
        />
      </>
    );
  }
  const chooseRecompositions = (ids: string[]) =>
    onChange({
      ...approach,
      recompositionIds: ids,
      scopeMap: ids.map(
        id =>
          approach.scopeMap.find(mapping => mapping.recompositionId === id) ?? {
            recompositionId: id,
            reproductionScopeKeys: [...scopeKeys],
            basis: { state: 'pending', statement: 'Serviços da recomposição a mapear.' },
          },
      ),
    });
  return (
    <>
      <Choices
        label="Recomposições deduzidas"
        options={recompositionIds.map(id => ({ id, label: id }))}
        chosen={approach.recompositionIds}
        onChange={chooseRecompositions}
      />
      <label>
        Conciliação com a reprodução
        <select
          value={approach.inclusion.state}
          onChange={event =>
            onChange({
              ...approach,
              inclusion: { ...approach.inclusion, state: event.target.value as typeof approach.inclusion.state },
            })
          }
        >
          {Object.entries(inclusionLabels).map(([state, label]) => (
            <option key={state} value={state}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Fundamento da conciliação
        <input
          value={approach.inclusion.statement}
          onChange={event =>
            onChange({ ...approach, inclusion: { ...approach.inclusion, statement: event.target.value } })
          }
        />
      </label>
      {approach.scopeMap.map((mapping, index) => (
        <fieldset key={mapping.recompositionId} aria-label={`Mapa da recomposição ${mapping.recompositionId}`}>
          <legend>Escopo recomposto por {mapping.recompositionId}</legend>
          <Choices
            label="Escopo da reprodução"
            options={scopeKeys.map(key => ({ id: key, label: key }))}
            chosen={mapping.reproductionScopeKeys}
            onChange={keys =>
              onChange({
                ...approach,
                scopeMap: replaceAt(approach.scopeMap, index, { ...mapping, reproductionScopeKeys: keys }),
              })
            }
          />
          <DeclarationFields
            legend="Fundamento do mapa"
            value={mapping.basis}
            evidence={evidence}
            onChange={basis =>
              onChange({ ...approach, scopeMap: replaceAt(approach.scopeMap, index, { ...mapping, basis }) })
            }
          />
        </fieldset>
      ))}
    </>
  );
}

function TreatmentFields({
  treatment,
  composition,
  recompositionIds,
  evidence,
  onChange,
  onRemove,
}: {
  treatment: CostDepreciationTreatment;
  composition: CostComposition;
  recompositionIds: readonly string[];
  evidence: readonly Evidence[];
  onChange: (treatment: CostDepreciationTreatment) => void;
  onRemove: () => void;
}) {
  const scopeKeys = composition.components
    .filter(component => treatment.componentIds.includes(component.id))
    .flatMap(component => component.scopeKeys);
  return (
    <fieldset aria-label={`Tratamento ${treatment.id}`}>
      <legend>Tratamento {treatment.id}</legend>
      <Choices
        label="Benfeitorias depreciadas"
        options={composition.components.map(component => ({
          id: component.id,
          label: component.designation || component.id,
        }))}
        chosen={treatment.componentIds}
        onChange={componentIds => onChange({ ...treatment, componentIds })}
      />
      <MemoryFields value={treatment.memory} evidence={evidence} onChange={memory => onChange({ ...treatment, memory })} />
      <label>
        Via
        <select
          value={treatment.approach.method}
          onChange={event =>
            onChange({
              ...treatment,
              approach: event.target.value === 'analytical' ? analyticalApproach() : coefficientApproach(),
            })
          }
        >
          <option value="documented_coefficient">Coeficiente documentado</option>
          <option value="analytical">Analítica (recomposição)</option>
        </select>
      </label>
      <ApproachFields
        approach={treatment.approach}
        scopeKeys={scopeKeys}
        recompositionIds={recompositionIds}
        evidence={evidence}
        onChange={approach => onChange({ ...treatment, approach })}
      />
      <button type="button" onClick={onRemove}>
        Retirar tratamento
      </button>
    </fieldset>
  );
}

function FoundationItemFields({
  item,
  composition,
  onChange,
}: {
  item: CostFoundationItem;
  composition: CostComposition;
  onChange: (item: CostFoundationItem) => void;
}) {
  return (
    <fieldset aria-label={`Item ${item.item}`}>
      <legend>
        Item {item.item}: {foundationItemLabels[item.item]}
      </legend>
      <label>
        Julgamento
        <select
          value={item.state}
          onChange={event => {
            const state = event.target.value as CostFoundationItem['state'];
            onChange({ ...item, state, proposedGrade: state === 'declared' ? (item.proposedGrade ?? 1) : null });
          }}
        >
          {Object.entries(foundationStateLabels).map(([state, label]) => (
            <option key={state} value={state}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {item.state === 'declared' && (
        <label>
          Nível proposto
          <select
            value={item.proposedGrade ?? 1}
            onChange={event => onChange({ ...item, proposedGrade: Number(event.target.value) as 1 | 2 | 3 })}
          >
            <option value={1}>I</option>
            <option value={2}>II</option>
            <option value={3}>III</option>
          </select>
        </label>
      )}
      <Choices
        label="Escopo julgado"
        options={composition.components.map(component => ({
          id: component.id,
          label: component.designation || component.id,
        }))}
        chosen={item.componentIds}
        onChange={componentIds => onChange({ ...item, componentIds })}
      />
      <label>
        Motivo
        <input value={item.statement} onChange={event => onChange({ ...item, statement: event.target.value })} />
      </label>
    </fieldset>
  );
}

/** Editor da depreciação no rascunho do caso, sobre a composição do custo declarada. */
export function CostDepreciationEditor({
  value,
  document,
  disabled,
  onChange,
  onRemove,
}: {
  value: CostDepreciation | undefined;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (value: CostDepreciation) => void;
  onRemove: () => void;
}) {
  const composition = document.costComposition;
  if (!composition) {
    if (!value) return <p>A depreciação deduz a reprodução: declare antes a composição do custo.</p>;
    return (
      <p role="alert">
        A depreciação exige a composição do custo.{' '}
        <button type="button" disabled={disabled} onClick={onRemove}>
          Retirar a depreciação
        </button>
      </p>
    );
  }
  if (!value) {
    return (
      <button type="button" disabled={disabled} onClick={() => onChange(newCostDepreciation(composition))}>
        Declarar a depreciação das benfeitorias
      </button>
    );
  }
  const evidence = document.evidence ?? [];
  const update = (patch: Partial<CostDepreciation>) => onChange({ ...value, ...patch });
  const recompositionIds = value.recompositions.map(item => item.id);
  const { foundation } = value;
  return (
    <fieldset disabled={disabled} aria-label="Depreciação das benfeitorias">
      <legend>Depreciação e custo de reedição (sem terreno)</legend>
      <h3>Tratamentos</h3>
      {value.treatments.map((treatment, index) => (
        <TreatmentFields
          key={index}
          treatment={treatment}
          composition={composition}
          recompositionIds={recompositionIds}
          evidence={evidence}
          onChange={next =>
            update({
              treatments: replaceAt(value.treatments, index, {
                ...next,
                memory:
                  next.componentIds.length > 1 && next.memory.homogeneity.state === 'not_applicable'
                    ? { ...next.memory, homogeneity: newMemory(2).homogeneity }
                    : next.memory,
              }),
            })
          }
          onRemove={() => update({ treatments: withoutAt(value.treatments, index) })}
        />
      ))}
      <button type="button" onClick={() => update({ treatments: [...value.treatments, newTreatment([], value.treatments)] })}>
        Acrescentar tratamento
      </button>
      <h3>Orçamentos de recomposição</h3>
      {value.recompositions.map((repair, index) => (
        <fieldset key={index} aria-label={`Recomposição ${repair.id}`}>
          <legend>Recomposição {repair.id}</legend>
          <label>
            Designação
            <input
              value={repair.designation}
              onChange={event =>
                update({
                  recompositions: replaceAt(value.recompositions, index, { ...repair, designation: event.target.value }),
                })
              }
            />
          </label>
          <BudgetFields
            component={{ method: 'budget', ...repair }}
            sources={composition.sources}
            evidence={evidence}
            onChange={({ method: _, ...next }) =>
              update({
                recompositions: replaceAt(value.recompositions, index, {
                  ...next,
                  scopeKeys: next.lines.map(line => line.serviceKey).filter(Boolean),
                }),
              })
            }
          />
          <CoverageMapFields
            items={repair.coverage}
            onChange={coverage =>
              update({ recompositions: replaceAt(value.recompositions, index, { ...repair, coverage }) })
            }
          />
          <button type="button" onClick={() => update({ recompositions: withoutAt(value.recompositions, index) })}>
            Retirar recomposição
          </button>
        </fieldset>
      ))}
      <button
        type="button"
        onClick={() => update({ recompositions: [...value.recompositions, newRecomposition(value.recompositions)] })}
      >
        Acrescentar orçamento de recomposição
      </button>
      <h3>Fundamentação (Tabelas 6/7)</h3>
      {foundation.items.map((item, index) => (
        <FoundationItemFields
          key={item.item}
          item={item}
          composition={composition}
          onChange={next => update({ foundation: { ...foundation, items: replaceAt(foundation.items, index, next) } })}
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
      <button type="button" onClick={onRemove}>
        Retirar depreciação
      </button>
    </fieldset>
  );
}

const money = (amount: { display2: string } | null) => (amount ? formatExact(amount.display2) : 'indisponível');

/** Custo de reedição conferido pelo núcleo: R, perda e CB por tratamento, grau e recusas. */
export function CostReeditionView({ reedition }: { reedition: CostReedition }) {
  const { table7 } = reedition.foundation;
  return (
    <section className="runtime-card" aria-label="Custo de reedição">
      <h3>Custo de reedição das benfeitorias</h3>
      <div className="runtime-table-wrap">
        <table>
          <caption>Tratamentos (sem terreno)</caption>
          <thead>
            <tr>
              <th scope="col">Tratamento</th>
              <th scope="col">R</th>
              <th scope="col">Memória</th>
              <th scope="col">Perda P</th>
              <th scope="col">CB</th>
            </tr>
          </thead>
          <tbody>
            {reedition.treatments.map(row => (
              <tr key={row.id}>
                <th scope="row">
                  {row.id} ({row.componentIds.join(', ')})
                </th>
                <td>{money(row.reproduction)}</td>
                <td>
                  {row.detail.method === 'documented_coefficient'
                    ? `VR ${money(row.detail.residual)}, D ${money(row.detail.depreciableBase)}, d ${
                        row.detail.lossRate ? formatExact(row.detail.lossRate) : 'indisponível'
                      }`
                    : `recomposição ${money(row.detail.recompositionTotal)}`}
                </td>
                <td>{money(row.loss)}</td>
                <td>{money(row.reedition)}</td>
              </tr>
            ))}
            <tr>
              <th scope="row" colSpan={4}>
                Total do custo de reedição
              </th>
              <td>
                <strong>{money(reedition.total)}</strong>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      {reedition.roundingAdjustment && reedition.roundingAdjustment !== '0.00' && (
        <p>Conciliação de arredondamento: {formatExact(reedition.roundingAdjustment)}.</p>
      )}
      <p>
        Tabela 7: {framingStateLabels[table7.state]}
        {table7.candidateGrade && `, grau candidato ${table7.candidateGrade}`}
        {table7.declaredTotalPoints !== null && ` (${table7.declaredTotalPoints} pontos declarados)`}. Nível
        proposto não é grau qualificado.
      </p>
      {reedition.pendingPremises.length > 0 && <p>Premissas pendentes: {reedition.pendingPremises.join(', ')}.</p>}
      <div role="list" aria-label="Recusas de adoção">
        {reedition.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {reeditionRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </section>
  );
}

/** Consulta explícita do custo de reedição da revisão confirmada; nada é gravado. */
export function CostReeditionRead({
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
    queryKey: ['cost-reedition', appraisal.id, appraisal.revision],
    queryFn: () => client.costReedition(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.costDepreciation) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Compor o custo de reedição da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; o custo de reedição usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <CostReeditionView reedition={query.data} />}
    </>
  );
}
