import { useState, type ReactNode } from 'react';
import {
  subjectSupport,
  type RegressionMethodResult,
  type RuntimeDocument,
  type SubjectSupport,
  type SupportBlockKey,
  type SupportNote,
} from '@aimob/contracts';
import { formatNumeric, formatOrReason, formatSignificant, formatSignificantOrReason } from './numeric-format';
import { justificationProblem } from './sanitation';
import { CartesianGrid, Line, ComposedChart, Scatter, Tooltip, XAxis, YAxis } from 'recharts';

/**
 * Suporte multivariado do avaliando (#676). Só apresenta o que o motor publicou na execução
 * congelada: não recalcula geometria, não exclui dados e não decide grau, valor ou adoção.
 */

const UNPUBLISHED = 'valor não publicado pelo motor';

const short = (hash: string) => `${hash.slice(0, 12)}…`;

const membershipLabel = {
  interior: 'Interior',
  boundary: 'Fronteira',
  exterior: 'Exterior',
  inside: 'Dentro (fronteira incluída)',
  outside: 'Fora',
} as const;
const coverageStatus = {
  observed: 'Observada',
  not_observed: 'Não observada',
  outside_declared_domain: 'Fora do domínio declarado',
  semantics_unavailable: 'Sem semântica declarada: cobertura de domínio não avaliável',
} as const;
const semanticsLabel = {
  declared: 'Escala declarada',
  scale_missing: 'Escala ausente: significado não declarado',
  contradictory_scale: 'Escala contraditória',
} as const;
const roleLabel = { qualitative: 'Estado discreto', metric: 'Numérica admitida', excluded: 'Fora da geometria' } as const;
const blockLabel: Record<SupportBlockKey, string> = {
  ranges: 'Faixas',
  coverage: 'Categorias e combinação',
  leverage: 'Alavancagem do ponto projetado',
  neighbors: 'Vizinhança',
  hull: 'Envoltório conjunto',
};

type Execution = { id: string; resultHash: string | null };
type Props = {
  execution: Execution;
  result: RegressionMethodResult;
  /** Documento salvo: a anotação entra numa nova revisão a partir dele. */
  document: RuntimeDocument;
  editable: boolean;
  onSaveNotes: (notes: SupportNote[], reason: string) => Promise<void>;
};

/** Estado de um bloco: só "calculado" mostra números; o resto mostra o motivo. */
function BlockState({ block }: { block: { status: string; reason?: string | undefined } }) {
  if (block.status === 'computed') return null;
  return (
    <p className="runtime-notice" role="status">
      {block.status === 'not_applicable' ? 'Não aplicável' : 'Indisponível'}: {block.reason}
    </p>
  );
}

/** Leva ao elemento na tabela de exame desta mesma execução, não à revisão viva da amostra. */
function ElementLink({ id }: { id: string }) {
  return (
    <a href={`#sanitation-row-${id}`} title="Elemento na evidência desta execução">
      {id}
    </a>
  );
}

function ElementList({ ids }: { ids: readonly string[] }) {
  if (ids.length === 0) return <span>nenhum</span>;
  return (
    <>
      {ids.map((id, index) => (
        <span key={id}>
          {index > 0 && ', '}
          <ElementLink id={id} />
        </span>
      ))}
    </>
  );
}

export function SupportPanel({ execution, result, document, editable, onSaveNotes }: Props) {
  const subjects = (result.projections ?? []).filter(item => item.subject_property_id);
  const [subjectId, setSubjectId] = useState(subjects[0]?.subject_property_id ?? '');
  const label = (key: string) => document.variables.find(item => item.key === key)?.label ?? key;
  const reading = subjectSupport(result, subjectId);
  return (
    <section className="runtime-card" aria-label="Suporte multivariado do avaliando">
      <h3>Suporte multivariado do avaliando</h3>
      <p className="runtime-notice">
        Evidência complementar para exame profissional e nova coleta. Não exclui dados, não altera
        o modelo, o valor adotado, o grau nem o enquadramento normativo de extrapolação, que
        permanece no seu bloco próprio.
      </p>
      {subjects.length > 1 && (
        <label>
          Avaliando
          <select value={subjectId} onChange={e => setSubjectId(e.target.value)}>
            {subjects.map(item => (
              <option key={item.subject_property_id} value={item.subject_property_id ?? ''}>
                {item.designation ?? item.subject_property_id}
              </option>
            ))}
          </select>
        </label>
      )}
      {reading.kind === 'absent' && (
        <p className="runtime-notice">
          Esta execução é anterior ao contrato de suporte: a análise está ausente e não é
          preenchida retroativamente. Execute novamente para obtê-la.
        </p>
      )}
      {reading.kind === 'unavailable' && (
        <p className="runtime-error" role="alert">
          Suporte indisponível: {reading.reason}
        </p>
      )}
      {reading.kind === 'available' && (
        <SupportView
          support={reading.support}
          label={label}
          notes={
            <SupportNotes
              execution={execution}
              subjectId={subjectId}
              supportHash={reading.support.support_hash}
              document={document}
              editable={editable}
              onSaveNotes={onSaveNotes}
            />
          }
        />
      )}
    </section>
  );
}

function SupportView({
  support,
  label,
  notes,
}: {
  support: SubjectSupport;
  label: (key: string) => string;
  notes: ReactNode;
}) {
  const { coverage, leverage, neighbors, hull, stratum, standardization } = support;
  return (
    <>
      <p>
        Contrato {support.contract.contract_id} {support.contract.contract_version} (
        <code title={support.contract.contract_hash}>{short(support.contract.contract_hash)}</code>
        ) · política {support.policy.policy_id} {support.policy.policy_version} (
        <code title={support.policy.policy_hash}>{short(support.policy.policy_hash)}</code>) ·
        suporte <code title={support.support_hash}>{short(support.support_hash)}</code>
      </p>
      <p>
        Estrato:{' '}
        {stratum.kind === 'exact_qualitative_tuple'
          ? `combinação exata dos estados qualitativos do avaliando (${stratum.variables.map(label).join(', ')})`
          : 'amostra ativa congelada (sem regressora qualitativa)'}
        , {stratum.element_count} elemento(s): <ElementList ids={stratum.element_ids} />
      </p>

      <h4>{blockLabel.ranges}</h4>
      <div className="runtime-table-wrap">
        <table aria-label="Faixas do avaliando">
          <thead>
            <tr>
              <th scope="col">Variável</th>
              <th scope="col">Papel</th>
              <th scope="col">Faixa original</th>
              <th scope="col">Avaliando</th>
              <th scope="col">Transformação</th>
              <th scope="col">Faixa transformada</th>
              <th scope="col">Avaliando transformado</th>
              <th scope="col">Na faixa individual</th>
            </tr>
          </thead>
          <tbody>
            {support.ranges.variables.map(range => (
              <tr key={range.variable}>
                <th scope="row" className="runtime-row-header">{label(range.variable)}</th>
                <td>{roleLabel[range.role]}</td>
                <td>
                  {formatNumeric(range.original.minimum, 4)} a {formatNumeric(range.original.maximum, 4)}
                </td>
                <td>{formatNumeric(range.original.subject, 4)}</td>
                <td>{range.transformation}</td>
                <td>
                  {formatNumeric(range.transformed.minimum, 4)} a {formatNumeric(range.transformed.maximum, 4)}
                </td>
                <td>
                  {formatOrReason(range.transformed.subject, range.unavailable_reason ?? UNPUBLISHED, 4)}
                </td>
                <td>{range.inside ? 'Sim' : 'Não'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <h4>{blockLabel.coverage}</h4>
      <BlockState block={coverage} />
      {coverage.status === 'computed' && (
        <>
          {coverage.variables.map(variable => (
            <div key={variable.variable}>
              <strong>{label(variable.variable)}</strong> · {semanticsLabel[variable.semantics_status]}
              <ul>
                {variable.states.map(state => (
                  <li key={state.value}>
                    Código {formatNumeric(state.value, 4)} — {state.meaning ?? 'significado não declarado'}:{' '}
                    {state.count} elemento(s)
                    {state.value === variable.subject_state.value ? ' (avaliando)' : ''}
                    {!state.declared ? ' · fora do domínio declarado' : ''}
                  </li>
                ))}
              </ul>
              <p>
                Estado do avaliando: {coverageStatus[variable.subject_state.status]}.
              </p>
            </div>
          ))}
          {coverage.combination && (
            <p>
              Combinação do avaliando ({coverage.combination.variables.map(label).join(' × ')}):{' '}
              <strong>{coverageStatus[coverage.combination.status]}</strong>,{' '}
              {coverage.combination.count} elemento(s): <ElementList ids={coverage.combination.element_ids} />
            </p>
          )}
          <details>
            <summary>Combinações observadas na amostra ({coverage.observed_combinations.length})</summary>
            <ul>
              {coverage.observed_combinations.map(item => (
                <li key={JSON.stringify(item.states)}>
                  {Object.entries(item.states)
                    .map(([key, value]) => `${label(key)} = ${formatNumeric(value, 4)}`)
                    .join('; ')}
                  : {item.count} elemento(s)
                </li>
              ))}
            </ul>
          </details>
        </>
      )}

      <h4>{blockLabel.leverage}</h4>
      <BlockState block={leverage} />
      {leverage.status === 'computed' && (
        <>
          <p>
            h₀ = <strong>{formatSignificantOrReason(leverage.value, UNPUBLISHED)}</strong> · média p/n ={' '}
            {formatOrReason(leverage.mean_leverage, UNPUBLISHED, 6)} · razão {formatOrReason(leverage.ratio_to_mean, UNPUBLISHED, 3)} ·
            referência prática {formatNumeric(leverage.multiplier, 4)} × p/n = {formatOrReason(leverage.reference, UNPUBLISHED, 6)}{' '}
            (p = {leverage.parameter_count}, n = {leverage.observation_count})
          </p>
          <p>
            <strong>{leverage.reading}</strong>
            {leverage.exceeds_one ? ' O valor excede 1 e é publicado sem truncamento.' : ''}
          </p>
          <details>
            <summary>Fórmula e proveniência</summary>
            <p>{leverage.formula}.</p>
            <p>{leverage.distinct_from}</p>
            <p>
              {support.policy.application} Fonte: {support.policy.provenance ?? support.policy.source_id}
            </p>
          </details>
        </>
      )}

      <h4>Padronização do estrato</h4>
      <BlockState block={standardization} />
      {standardization.status === 'computed' && standardization.parameters && (
        <div className="runtime-table-wrap">
          <table aria-label="Padronização do estrato">
            <thead>
              <tr>
                <th scope="col">Variável</th>
                <th scope="col">Transformação</th>
                <th scope="col">Média no estrato</th>
                <th scope="col">Desvio-padrão (n − 1)</th>
                <th scope="col">Avaliando padronizado</th>
              </tr>
            </thead>
            <tbody>
              {standardization.parameters.map(item => (
                <tr key={item.variable}>
                  <th scope="row" className="runtime-row-header">{label(item.variable)}</th>
                  <td>{item.transformation}</td>
                  <td>{formatSignificant(item.mean)}</td>
                  <td>{formatSignificant(item.standard_deviation)}</td>
                  <td>{formatSignificantOrReason(standardization.subject?.[item.variable], UNPUBLISHED)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <h4>{blockLabel.neighbors}</h4>
      <BlockState block={neighbors} />
      {neighbors.status === 'computed' && neighbors.items && (
        <>
          <p>
            Distância euclidiana em {(neighbors.dimensions ?? []).map(label).join(', ')}{' '}
            transformadas e padronizadas pelo estrato. {neighbors.note}
          </p>
          <div className="runtime-table-wrap">
            <table aria-label="Vizinhos do avaliando">
              <thead>
                <tr>
                  <th scope="col">Elemento</th>
                  <th scope="col">Distância</th>
                  {Object.keys(neighbors.items[0]?.original ?? {}).map(key => (
                    <th scope="col" key={key}>{label(key)}</th>
                  ))}
                  {Object.keys(neighbors.items[0]?.transformed ?? {}).map(key => (
                    <th scope="col" key={`t-${key}`}>{label(key)} (transformada)</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {neighbors.items.map(item => (
                  <tr key={item.element_id}>
                    <th scope="row" className="runtime-row-header">
                      <ElementLink id={item.element_id} />
                    </th>
                    <td>{formatSignificant(item.distance)}</td>
                    {Object.entries(item.original).map(([key, value]) => (
                      <td key={key}>{formatNumeric(value, 4)}</td>
                    ))}
                    {Object.entries(item.transformed).map(([key, value]) => (
                      <td key={`t-${key}`}>{formatSignificant(value)}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      <h4>{blockLabel.hull}</h4>
      <BlockState block={hull} />
      {hull.status === 'computed' && hull.membership && (
        <>
          <p>
            Pertença em {(hull.dimensions ?? []).map(label).join(', ')}:{' '}
            <strong>{membershipLabel[hull.membership]}</strong> · margem conjunta{' '}
            <strong>{formatSignificantOrReason(hull.margin, hull.margin_reason ?? UNPUBLISHED)}</strong> · tolerância de fronteira{' '}
            {formatSignificantOrReason(hull.tolerance, UNPUBLISHED)}
          </p>
          <p>{hull.reading}</p>
          <p className="runtime-notice">
            {hull.scope_note} {hull.margin != null && hull.margin_unit}
          </p>
          {hull.plot && <HullChart plot={hull.plot} dimensions={hull.dimensions ?? []} label={label} />}
        </>
      )}
      {hull.omitted_dimensions && hull.omitted_dimensions.length > 0 && (
        <details>
          <summary>Dimensões fora da geometria contínua</summary>
          <ul>
            {hull.omitted_dimensions.map(item => (
              <li key={item.variable}>
                {label(item.variable)}: {item.reason}
              </li>
            ))}
          </ul>
        </details>
      )}
      {notes}
    </>
  );
}

type Plot = NonNullable<NonNullable<SubjectSupport['hull']['plot']>>;

/** Gráfico conjunto até duas dimensões, nas coordenadas padronizadas publicadas pelo motor. */
function HullChart({
  plot,
  dimensions,
  label,
}: {
  plot: Plot;
  dimensions: readonly string[];
  label: (key: string) => string;
}) {
  const at = (coordinates: readonly number[]) => ({ x: coordinates[0] ?? 0, y: coordinates[1] ?? 0 });
  const byId = new Map(plot.points.map(point => [point.element_id, at(point.coordinates)]));
  const facets = plot.facets.map(ids => ids.map(id => byId.get(id)).filter(Boolean));
  return (
    <figure className="runtime-element-chart" aria-label="Envoltório conjunto padronizado">
      <figcaption>
        Envoltório padronizado: {dimensions.map(label).join(' × ')}
        {dimensions.length === 1 ? ' (eixo único)' : ''}
      </figcaption>
      <ComposedChart width={460} height={300} margin={{ top: 12, right: 16, bottom: 28, left: 8 }}>
        <CartesianGrid strokeDasharray="3 3" />
        <XAxis type="number" dataKey="x" domain={['auto', 'auto']} name={label(dimensions[0] ?? '')} />
        <YAxis type="number" dataKey="y" domain={['auto', 'auto']} name={label(dimensions[1] ?? '')} />
        <Tooltip />
        {facets.map((segment, index) => (
          <Line
            key={index}
            data={segment}
            dataKey="y"
            stroke="currentColor"
            dot={false}
            isAnimationActive={false}
            legendType="none"
          />
        ))}
        <Scatter name="Elementos do estrato" data={plot.points.map(p => ({ ...at(p.coordinates), id: p.element_id }))} />
        <Scatter name="Avaliando" data={[at(plot.subject)]} shape="diamond" />
      </ComposedChart>
    </figure>
  );
}

function SupportNotes({
  execution,
  subjectId,
  supportHash,
  document,
  editable,
  onSaveNotes,
}: {
  execution: Execution;
  subjectId: string;
  supportHash: string;
  document: RuntimeDocument;
  editable: boolean;
  onSaveNotes: Props['onSaveNotes'];
}) {
  const all = document.supportNotes ?? [];
  const mine = all.filter(note => note.executionId === execution.id && note.subjectId === subjectId);
  const [block, setBlock] = useState<SupportBlockKey>('hull');
  const [text, setText] = useState('');
  const [error, setError] = useState<string | null>(null);
  // Mesma regra do núcleo: entre 10 e 4000 caracteres não brancos.
  const problem = justificationProblem(text);
  const save = async () => {
    if (!execution.resultHash) return;
    const note: SupportNote = {
      subjectId,
      block,
      note: text.trim(),
      executionId: execution.id,
      resultHash: execution.resultHash,
      supportHash,
    };
    const others = all.filter(
      item => !(item.executionId === execution.id && item.subjectId === subjectId && item.block === block),
    );
    try {
      setError(null);
      await onSaveNotes(
        [...others, note],
        `Anotação profissional do suporte (${blockLabel[block]}) na execução ${execution.id}.`,
      );
      setText('');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };
  return (
    <>
      <h4>Anotação profissional</h4>
      <p className="runtime-notice">
        A anotação explica por que a limitação é aceita ou por que se recomenda nova coleta. Não
        apaga o diagnóstico nem concede aprovação metodológica; nova coleta ou mudança de modelo
        gera nova revisão e nova execução.
      </p>
      {mine.length > 0 && (
        <ul aria-label="Anotações deste avaliando">
          {mine.map(note => (
            <li key={note.block}>
              <strong>{blockLabel[note.block]}</strong>: {note.note}
            </li>
          ))}
        </ul>
      )}
      {editable && execution.resultHash && (
        <>
          <label>
            Bloco anotado
            <select value={block} onChange={e => setBlock(e.target.value as SupportBlockKey)}>
              {(Object.keys(blockLabel) as SupportBlockKey[]).map(key => (
                <option key={key} value={key}>
                  {blockLabel[key]}
                </option>
              ))}
            </select>
          </label>
          <label>
            Observação
            <textarea value={text} maxLength={4000} onChange={e => setText(e.target.value)} />
          </label>
          {text.length > 0 && problem && <p className="runtime-notice">{problem}</p>}
          <button type="button" disabled={problem != null} onClick={() => void save()}>
            Registrar anotação
          </button>
          {error && (
            <p role="alert" className="runtime-error">
              {error}
            </p>
          )}
        </>
      )}
    </>
  );
}
