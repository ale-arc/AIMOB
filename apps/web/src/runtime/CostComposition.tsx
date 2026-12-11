/**
 * Fontes, áreas e composição do custo de reprodução das benfeitorias (C1). Orçamento e CUB são
 * caminhos distintos por componente; terreno não entra. A composição vai no documento do caso e
 * é selada com a revisão; a reprodução é consultada sobre a revisão confirmada.
 */
import { useQuery } from '@tanstack/react-query';
import type {
  CostBudgetComponent,
  CostComposition,
  CostCubComponent,
  CostEquivalentArea,
  CostReproduction,
  CostSource,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';
import {
  CoverageMapFields,
  DeclarationFields,
  PriceField,
  TermFields,
} from './CostFields';
import { CostSourceImport } from './CostSourceImport';
import {
  areaKindLabels,
  coefficientOriginLabels,
  costRefusalLabels,
  newBudgetComponent,
  newCostComposition,
  newCostSource,
  newCubComponent,
  pendingDeclaration,
  publicationStateLabels,
  rateRoleLabels,
} from './cost-composition';
import { DecimalField, type Evidence } from './IncomeFields';
import { nextId } from './income-capitalization';
import { formatExact } from './income-schedule';

const replaceAt = <T,>(items: readonly T[], index: number, next: T) =>
  items.map((item, at) => (at === index ? next : item));
const withoutAt = <T,>(items: readonly T[], index: number) => items.filter((_, at) => at !== index);

function TextField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label>
      {label}
      <input value={value} onChange={event => onChange(event.target.value)} />
    </label>
  );
}

function SourceRows({ source, onChange }: { source: CostSource; onChange: (source: CostSource) => void }) {
  const data = source.data;
  if (data.kind === 'budget') {
    const rows = data.rows;
    const set = (index: number, patch: Partial<(typeof rows)[number]>) =>
      onChange({ ...source, data: { kind: 'budget', rows: replaceAt(rows, index, { ...rows[index]!, ...patch }) } });
    return (
      <fieldset aria-label={`Linhas de preço de ${source.id}`}>
        <legend>Linhas de preço ({rows.length})</legend>
        {rows.map((row, index) => (
          <div className="runtime-form-grid" key={index}>
            <TextField label="Id" value={row.id} onChange={id => set(index, { id })} />
            <TextField label="Serviço" value={row.serviceKey} onChange={serviceKey => set(index, { serviceKey })} />
            <TextField label="Código" value={row.code} onChange={code => set(index, { code })} />
            <TextField label="Descrição" value={row.description} onChange={description => set(index, { description })} />
            <TextField label="Unidade" value={row.unit} onChange={unit => set(index, { unit })} />
            <PriceField label="Custo unitário" value={row.unitCost} onChange={unitCost => set(index, { unitCost })} />
            <button type="button" onClick={() => onChange({ ...source, data: { kind: 'budget', rows: withoutAt(rows, index) } })}>
              Retirar linha
            </button>
          </div>
        ))}
        <button
          type="button"
          onClick={() =>
            onChange({
              ...source,
              data: {
                kind: 'budget',
                rows: [...rows, { id: nextId('linha', rows), serviceKey: '', code: '', description: '', unit: '', unitCost: { state: 'pending', reason: 'Preço ainda não informado.' } }],
              },
            })
          }
        >
          Acrescentar linha
        </button>
      </fieldset>
    );
  }
  const rows = data.rows;
  const set = (index: number, patch: Partial<(typeof rows)[number]>) =>
    onChange({ ...source, data: { kind: 'cub', rows: replaceAt(rows, index, { ...rows[index]!, ...patch }) } });
  return (
    <fieldset aria-label={`Linhas CUB de ${source.id}`}>
      <legend>Projetos-padrão ({rows.length})</legend>
      {rows.map((row, index) => (
        <div className="runtime-form-grid" key={index}>
          <TextField label="Id" value={row.id} onChange={id => set(index, { id })} />
          <TextField label="Projeto-padrão" value={row.standardProject} onChange={standardProject => set(index, { standardProject })} />
          <TextField label="Padrão construtivo" value={row.constructionStandard} onChange={constructionStandard => set(index, { constructionStandard })} />
          <TextField label="Série" value={row.series} onChange={series => set(index, { series })} />
          <PriceField label="CUB (R$/m² equivalente)" value={row.unitCost} onChange={unitCost => set(index, { unitCost })} />
          <button type="button" onClick={() => onChange({ ...source, data: { kind: 'cub', rows: withoutAt(rows, index) } })}>
            Retirar linha
          </button>
        </div>
      ))}
      <button
        type="button"
        onClick={() =>
          onChange({
            ...source,
            data: {
              kind: 'cub',
              rows: [...rows, { id: nextId('linha', rows), standardProject: '', constructionStandard: '', series: '', unitCost: { state: 'pending', reason: 'CUB ainda não informado.' } }],
            },
          })
        }
      >
        Acrescentar projeto-padrão
      </button>
    </fieldset>
  );
}

function SourceFields({
  source,
  evidence,
  client,
  onChange,
  onRemove,
}: {
  source: CostSource;
  evidence: readonly Evidence[];
  client: AimobClient;
  onChange: (source: CostSource) => void;
  onRemove: () => void;
}) {
  const optional = (key: 'issuedAt' | 'competence', value: string) => {
    const rest: CostSource = { ...source };
    delete (rest as { issuedAt?: string; competence?: string })[key];
    onChange(value ? { ...rest, [key]: value } : rest);
  };
  return (
    <fieldset aria-label={`Fonte ${source.id}`}>
      <legend>
        Fonte {source.id} — {source.data.kind === 'budget' ? 'orçamento' : 'CUB'}
      </legend>
      <TextField label="Título" value={source.title} onChange={title => onChange({ ...source, title })} />
      <TextField label="Emissor" value={source.issuer} onChange={issuer => onChange({ ...source, issuer })} />
      <TextField label="Publicação original" value={source.publication} onChange={publication => onChange({ ...source, publication })} />
      <label>
        Competência (mês)
        <input type="month" value={source.competence ?? ''} onChange={event => optional('competence', event.target.value)} />
      </label>
      <label>
        Data de publicação
        <input type="date" value={source.issuedAt ?? ''} onChange={event => optional('issuedAt', event.target.value)} />
      </label>
      <TextField label="O que a data representa" value={source.dateStatement} onChange={dateStatement => onChange({ ...source, dateStatement })} />
      <TextField label="UF" value={source.region.state} onChange={state => onChange({ ...source, region: { ...source.region, state } })} />
      <TextField
        label="Município"
        value={source.region.municipality ?? ''}
        onChange={municipality => {
          const { municipality: _, ...region } = source.region;
          onChange({ ...source, region: municipality ? { ...region, municipality } : region });
        }}
      />
      <DeclarationFields
        legend="Regime de encargos"
        value={source.chargeRegime}
        evidence={evidence}
        onChange={chargeRegime => onChange({ ...source, chargeRegime })}
      />
      <TextField label="Condições de uso" value={source.conditionsOfUse} onChange={conditionsOfUse => onChange({ ...source, conditionsOfUse })} />
      <fieldset aria-label={`Cobertura da publicação ${source.id}`}>
        <legend>O que a publicação inclui ou exclui</legend>
        {source.coverage.map((item, index) => (
          <div className="runtime-form-grid" key={index}>
            <TextField label="Parcela" value={item.key} onChange={key => onChange({ ...source, coverage: replaceAt(source.coverage, index, { ...item, key }) })} />
            <label>
              Situação
              <select
                value={item.state}
                onChange={event =>
                  onChange({
                    ...source,
                    coverage: replaceAt(source.coverage, index, { ...item, state: event.target.value as typeof item.state }),
                  })
                }
              >
                {Object.entries(publicationStateLabels).map(([state, label]) => (
                  <option key={state} value={state}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <TextField label="Fundamento" value={item.statement} onChange={statement => onChange({ ...source, coverage: replaceAt(source.coverage, index, { ...item, statement }) })} />
            <button type="button" onClick={() => onChange({ ...source, coverage: withoutAt(source.coverage, index) })}>
              Retirar item
            </button>
          </div>
        ))}
        <button
          type="button"
          onClick={() => onChange({ ...source, coverage: [...source.coverage, { key: '', state: 'pending', statement: 'Cobertura a conferir na publicação.' }] })}
        >
          Acrescentar cobertura da publicação
        </button>
      </fieldset>
      {source.import && (
        <p>
          Linhas importadas de {source.import.fileName}, aba {source.import.sheet} (SHA-256{' '}
          {source.import.sha256.slice(0, 12)}…): {source.import.justification}
        </p>
      )}
      <CostSourceImport
        kind={source.data.kind}
        disabled={false}
        onReadWorkbook={bytes => client.readWorkbook(bytes)}
        onPreview={request => client.previewCostSourceImport(request)}
        onApply={(data, provenance) => onChange({ ...source, data, import: provenance })}
      />
      <SourceRows source={source} onChange={onChange} />
      <button type="button" onClick={onRemove}>
        Retirar fonte
      </button>
    </fieldset>
  );
}

export function BudgetFields({
  component,
  sources,
  evidence,
  onChange,
}: {
  component: CostBudgetComponent;
  sources: readonly CostSource[];
  evidence: readonly Evidence[];
  onChange: (component: CostBudgetComponent) => void;
}) {
  const budgetSources = sources.filter(source => source.data.kind === 'budget');
  const rowsOf = (id: string) => budgetSources.find(source => source.id === id)?.data.rows ?? [];
  const incidence = component.incidence;
  return (
    <>
      {component.lines.map((line, index) => {
        const set = (patch: Partial<typeof line>) =>
          onChange({ ...component, lines: replaceAt(component.lines, index, { ...line, ...patch }) });
        return (
          <fieldset key={index} aria-label={`Linha ${line.id}`}>
            <legend>Serviço {line.id}</legend>
            <label>
              Fonte
              <select value={line.sourceId} onChange={event => set({ sourceId: event.target.value, rowId: '' })}>
                <option value="">Escolha a fonte</option>
                {budgetSources.map(source => (
                  <option key={source.id} value={source.id}>
                    {source.title || source.id}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Linha de preço
              <select
                value={line.rowId}
                onChange={event => {
                  const row = rowsOf(line.sourceId).find(item => item.id === event.target.value);
                  set(row && 'serviceKey' in row ? { rowId: row.id, serviceKey: row.serviceKey, unit: row.unit } : { rowId: event.target.value });
                }}
              >
                <option value="">Escolha a linha</option>
                {rowsOf(line.sourceId).map(row => (
                  <option key={row.id} value={row.id}>
                    {'description' in row ? `${row.id} — ${row.description}` : row.id}
                  </option>
                ))}
              </select>
            </label>
            <p>
              {line.rowId
                ? `Serviço ${line.serviceKey || 'não publicado pela linha de preço'}, unidade ${line.unit || 'não publicada pela linha de preço'} (da linha publicada).`
                : 'Serviço e unidade pendentes: escolha a linha de preço.'}
            </p>
            <DecimalField label="Quantidade" value={line.quantity} onChange={quantity => set({ quantity })} />
            <DeclarationFields
              legend="Origem da quantidade"
              value={line.quantityBasis}
              evidence={evidence}
              onChange={quantityBasis => set({ quantityBasis })}
            />
            <button
              type="button"
              onClick={() => {
                const lines = withoutAt(component.lines, index);
                onChange({ ...component, lines, scopeKeys: lines.map(item => item.serviceKey) });
              }}
            >
              Retirar serviço
            </button>
          </fieldset>
        );
      })}
      <button
        type="button"
        onClick={() =>
          onChange({
            ...component,
            lines: [
              ...component.lines,
              {
                id: nextId('servico', component.lines),
                serviceKey: '',
                quantity: '0',
                quantityBasis: pendingDeclaration('Quantidade a medir ou justificar.'),
                unit: '',
                sourceId: '',
                rowId: '',
              },
            ],
          })
        }
      >
        Acrescentar serviço
      </button>
      <fieldset aria-label="Incidência sobre o custo direto">
        <legend>Incidência sobre o custo direto</legend>
        <label>
          Situação
          <select
            value={incidence.state}
            onChange={event => {
              const state = event.target.value as typeof incidence.state;
              onChange({
                ...component,
                incidence:
                  state === 'declared'
                    ? { state, rates: [] }
                    : { state, statement: state === 'pending' ? 'Incidência a declarar.' : 'Sem incidência sobre o custo direto.' },
              });
            }}
          >
            <option value="declared">Taxas declaradas</option>
            <option value="not_applicable">Não aplicável</option>
            <option value="pending">Pendente</option>
          </select>
        </label>
        {incidence.state !== 'declared' ? (
          <TextField
            label="Fundamento"
            value={incidence.statement}
            onChange={statement => onChange({ ...component, incidence: { ...incidence, statement } })}
          />
        ) : (
          <>
            {incidence.rates.map((rate, index) => {
              const set = (next: typeof rate) =>
                onChange({ ...component, incidence: { state: 'declared', rates: replaceAt(incidence.rates, index, next) } });
              return (
                <div key={index} className="runtime-form-grid">
                  <label>
                    Papel
                    <select
                      value={rate.role}
                      onChange={event => {
                        const role = event.target.value as typeof rate.role;
                        set({ ...rate, role, term: { ...rate.term, coverageKey: role } });
                      }}
                    >
                      {Object.entries(rateRoleLabels).map(([role, label]) => (
                        <option key={role} value={role}>
                          {label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Base
                    <select value={rate.base} onChange={event => set({ ...rate, base: event.target.value as typeof rate.base })}>
                      <option value="previous">Valor acumulado até a taxa anterior</option>
                      <option value="direct">Custo direto</option>
                    </select>
                  </label>
                  <TermFields legend={`Taxa ${index + 1}`} value={rate.term} onChange={term => set({ ...rate, term })} />
                  <button
                    type="button"
                    onClick={() => onChange({ ...component, incidence: { state: 'declared', rates: withoutAt(incidence.rates, index) } })}
                  >
                    Retirar taxa
                  </button>
                </div>
              );
            })}
            <button
              type="button"
              onClick={() =>
                onChange({
                  ...component,
                  incidence: {
                    state: 'declared',
                    rates: [
                      ...incidence.rates,
                      { role: 'bdi', base: 'previous', term: { state: 'pending', coverageKey: 'bdi', statement: 'Taxa a fundamentar.' } },
                    ],
                  },
                })
              }
            >
              Acrescentar taxa
            </button>
          </>
        )}
      </fieldset>
    </>
  );
}

function AreaFields({
  area,
  evidence,
  onChange,
  onRemove,
}: {
  area: CostEquivalentArea;
  evidence: readonly Evidence[];
  onChange: (area: CostEquivalentArea) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Área ${area.id}`}>
      <legend>Área {area.id}</legend>
      <label>
        Categoria medida
        <select value={area.kind} onChange={event => onChange({ ...area, kind: event.target.value as CostEquivalentArea['kind'] })}>
          {Object.entries(areaKindLabels).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <DecimalField label="Área medida (m²)" value={area.value} onChange={value => onChange({ ...area, value })} />
      <PriceField label="Coeficiente de equivalência" value={area.coefficient} onChange={coefficient => onChange({ ...area, coefficient })} />
      <label>
        Origem do coeficiente
        <select
          value={area.coefficientOrigin}
          onChange={event => onChange({ ...area, coefficientOrigin: event.target.value as CostEquivalentArea['coefficientOrigin'] })}
        >
          {Object.entries(coefficientOriginLabels).map(([origin, label]) => (
            <option key={origin} value={origin}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <DeclarationFields legend="Critério do coeficiente" value={area.criterion} evidence={evidence} onChange={criterion => onChange({ ...area, criterion })} />
      <DeclarationFields legend="Desvio do parâmetro médio" value={area.departure} evidence={evidence} onChange={departure => onChange({ ...area, departure })} />
      <button type="button" onClick={onRemove}>
        Retirar área
      </button>
    </fieldset>
  );
}

function CubFields({
  component,
  sources,
  evidence,
  onChange,
}: {
  component: CostCubComponent;
  sources: readonly CostSource[];
  evidence: readonly Evidence[];
  onChange: (component: CostCubComponent) => void;
}) {
  const cubSources = sources.filter(source => source.data.kind === 'cub');
  const rows = cubSources.find(source => source.id === component.sourceId)?.data.rows ?? [];
  return (
    <>
      <label>
        Fonte CUB
        <select value={component.sourceId} onChange={event => onChange({ ...component, sourceId: event.target.value, rowId: '' })}>
          <option value="">Escolha a fonte</option>
          {cubSources.map(source => (
            <option key={source.id} value={source.id}>
              {source.title || source.id}
            </option>
          ))}
        </select>
      </label>
      <label>
        Projeto-padrão
        <select value={component.rowId} onChange={event => onChange({ ...component, rowId: event.target.value })}>
          <option value="">Escolha o projeto-padrão</option>
          {rows.map(row => (
            <option key={row.id} value={row.id}>
              {'standardProject' in row ? `${row.standardProject} ${row.constructionStandard} (${row.series})` : row.id}
            </option>
          ))}
        </select>
      </label>
      <DeclarationFields
        legend="Correspondência com a benfeitoria"
        value={component.matching}
        evidence={evidence}
        onChange={matching => onChange({ ...component, matching })}
      />
      {component.areas.map((area, index) => (
        <AreaFields
          key={index}
          area={area}
          evidence={evidence}
          onChange={next => onChange({ ...component, areas: replaceAt(component.areas, index, next) })}
          onRemove={() => onChange({ ...component, areas: withoutAt(component.areas, index) })}
        />
      ))}
      <button
        type="button"
        onClick={() =>
          onChange({
            ...component,
            areas: [
              ...component.areas,
              {
                id: nextId('area', component.areas),
                kind: 'real',
                value: '0',
                coefficient: { state: 'pending', reason: 'Coeficiente a calcular ou justificar.' },
                coefficientOrigin: 'calculated',
                criterion: pendingDeclaration('Critério do coeficiente a declarar.'),
                departure: pendingDeclaration('Desvio do parâmetro médio a examinar.'),
              },
            ],
          })
        }
      >
        Acrescentar área
      </button>
      {(['OE', 'OI', 'OFe', 'OFd'] as const).map(key => (
        <TermFields
          key={key}
          legend={key === 'OFd' ? 'Dedução OFd' : `Complemento ${key}`}
          value={component.additions[key]}
          onChange={term => onChange({ ...component, additions: { ...component.additions, [key]: term } })}
        />
      ))}
      {(['A', 'F', 'L'] as const).map(key => (
        <TermFields
          key={key}
          legend={`Taxa ${key}`}
          value={component.rates[key]}
          onChange={term => onChange({ ...component, rates: { ...component.rates, [key]: term } })}
        />
      ))}
    </>
  );
}

function ComponentFields({
  component,
  sources,
  evidence,
  onChange,
  onRemove,
}: {
  component: CostComposition['components'][number];
  sources: readonly CostSource[];
  evidence: readonly Evidence[];
  onChange: (component: CostComposition['components'][number]) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Componente ${component.id}`}>
      <legend>
        Benfeitoria {component.id} — {component.method === 'budget' ? 'orçamento' : 'CUB'}
      </legend>
      <TextField label="Designação" value={component.designation} onChange={designation => onChange({ ...component, designation })} />
      {component.method === 'budget' ? (
        <BudgetFields
          component={component}
          sources={sources}
          evidence={evidence}
          onChange={next => onChange({ ...next, scopeKeys: next.lines.map(line => line.serviceKey).filter(Boolean) })}
        />
      ) : (
        <CubFields component={component} sources={sources} evidence={evidence} onChange={onChange} />
      )}
      <CoverageMapFields items={component.coverage} onChange={coverage => onChange({ ...component, coverage })} />
      <button type="button" onClick={onRemove}>
        Retirar benfeitoria
      </button>
    </fieldset>
  );
}

/** Editor da composição do custo no rascunho do caso. */
export function CostCompositionEditor({
  value,
  document,
  client,
  disabled,
  onChange,
  onRemove,
}: {
  value: CostComposition | undefined;
  document: RuntimeDocument;
  client: AimobClient;
  disabled: boolean;
  onChange: (value: CostComposition) => void;
  onRemove: () => void;
}) {
  if (!value) {
    return (
      <button type="button" disabled={disabled} onClick={() => onChange(newCostComposition(document.baseDate))}>
        Declarar fontes e composição do custo
      </button>
    );
  }
  const evidence = document.evidence ?? [];
  const update = (patch: Partial<CostComposition>) => onChange({ ...value, ...patch });
  return (
    <fieldset disabled={disabled} aria-label="Composição do custo">
      <legend>Custo de reprodução das benfeitorias (sem terreno)</legend>
      {value.baseDate !== document.baseDate && (
        <p role="alert">
          A data-base da composição ({value.baseDate}) difere da do caso ({document.baseDate}).{' '}
          <button type="button" onClick={() => update({ baseDate: document.baseDate })}>
            Adotar a data-base do caso
          </button>
        </p>
      )}
      <h3>Fontes</h3>
      {value.sources.map((source, index) => (
        <SourceFields
          key={index}
          source={source}
          evidence={evidence}
          client={client}
          onChange={next => update({ sources: replaceAt(value.sources, index, next) })}
          onRemove={() => update({ sources: withoutAt(value.sources, index) })}
        />
      ))}
      <button type="button" onClick={() => update({ sources: [...value.sources, newCostSource('budget', value.sources)] })}>
        Acrescentar fonte de orçamento
      </button>
      <button type="button" onClick={() => update({ sources: [...value.sources, newCostSource('cub', value.sources)] })}>
        Acrescentar fonte CUB
      </button>
      <h3>Benfeitorias</h3>
      {value.components.map((component, index) => (
        <ComponentFields
          key={index}
          component={component}
          sources={value.sources}
          evidence={evidence}
          onChange={next => update({ components: replaceAt(value.components, index, next) })}
          onRemove={() => update({ components: withoutAt(value.components, index) })}
        />
      ))}
      <button type="button" onClick={() => update({ components: [...value.components, newBudgetComponent(value.components)] })}>
        Acrescentar benfeitoria por orçamento
      </button>
      <button
        type="button"
        onClick={() =>
          update({
            components: [
              ...value.components,
              newCubComponent(value.components, value.sources.find(source => source.data.kind === 'cub')),
            ],
          })
        }
      >
        Acrescentar benfeitoria por CUB
      </button>
      <button type="button" onClick={onRemove}>
        Retirar composição do custo
      </button>
    </fieldset>
  );
}

const money = (amount: { display2: string } | null) => (amount ? formatExact(amount.display2) : 'indisponível');

/** Reprodução conferida pelo núcleo: componentes, total, conciliação e recusas. */
export function CostReproductionView({ reproduction }: { reproduction: CostReproduction }) {
  return (
    <section className="runtime-card" aria-label="Reprodução do custo">
      <h3>Custo de reprodução das benfeitorias</h3>
      <div className="runtime-table-wrap">
        <table>
          <caption>Componentes (sem terreno; não é custo de reedição)</caption>
          <tbody>
            {reproduction.components.map(component => (
              <tr key={component.id}>
                <th scope="row">
                  {component.designation} ({component.budget ? 'orçamento' : 'CUB'})
                  {component.cub?.equivalentArea && `, S = ${formatExact(component.cub.equivalentArea)} m²`}
                  {component.cub?.unitCost && `, C = ${formatExact(component.cub.unitCost.display2)}/m²`}
                  {component.budget?.direct && `, direto ${money(component.budget.direct)}`}
                </th>
                <td>{money(component.reproduction)}</td>
              </tr>
            ))}
            <tr>
              <th scope="row">Total da reprodução</th>
              <td>
                <strong>{money(reproduction.total)}</strong>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      {reproduction.roundingAdjustment && reproduction.roundingAdjustment !== '0.00' && (
        <p>Conciliação de arredondamento: {formatExact(reproduction.roundingAdjustment)}.</p>
      )}
      {reproduction.pendingPremises.length > 0 && (
        <p>Premissas pendentes: {reproduction.pendingPremises.join(', ')}.</p>
      )}
      <div role="list" aria-label="Recusas de adoção">
        {reproduction.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {costRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </section>
  );
}

/** Consulta explícita da reprodução da revisão confirmada; nada é gravado. */
export function CostReproductionRead({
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
    queryKey: ['cost-reproduction', appraisal.id, appraisal.revision],
    queryFn: () => client.costReproduction(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.costComposition) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Compor a reprodução da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; a composição usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <CostReproductionView reproduction={query.data} />}
    </>
  );
}
