import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  isVerdictCurrent,
  modelBehavior,
  type CoherenceVerdict,
  type ElasticityPoint,
  type RegressionMethodResult,
  type ResponseCurve,
  type RuntimeDocument,
} from '@aimob/contracts';
import {
  CartesianGrid,
  ComposedChart,
  Line,
  ResponsiveContainer,
  Scatter,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import type { AimobClient } from './api';
import { decimal, elasticityReading } from './elasticity';
import { formatMoney } from './numeric-format';

const verdictLabel: Record<CoherenceVerdict['verdict'], string> = {
  coherent: 'Coerente com o mercado',
  not_coherent: 'Não coerente com o mercado',
};

type Execution = { id: string; method: string; resultHash: string | null };

type Props = {
  client: AimobClient;
  execution: Execution;
  /** Regressão concluída mais recente: referência para marcar vereditos desatualizados. */
  latest: Execution | undefined;
  result: RegressionMethodResult;
  /** Documento salvo: o veredito entra numa nova revisão a partir dele. */
  document: RuntimeDocument;
  editable: boolean;
  onSaveVerdicts: (verdicts: CoherenceVerdict[], reason: string) => Promise<void>;
};

function pointLabel(point: ElasticityPoint): string {
  return point.point_kind === 'sample_mean'
    ? 'Média das regressoras (sem avaliando)'
    : point.designation ?? 'Avaliando';
}

export function ModelBehaviorPanel({
  client,
  execution,
  latest,
  result,
  document,
  editable,
  onSaveVerdicts,
}: Props) {
  const behavior = modelBehavior(result);
  const [pointIndex, setPointIndex] = useState(0);
  const [variable, setVariable] = useState('');
  const regressors = Object.keys(result.transformations);
  const label = (key: string) =>
    document.variables.find(item => item.key === key)?.label ?? key;
  const point = behavior?.elasticity.points[pointIndex];
  const subjectId = point?.point_kind === 'subject' ? point.subject_property_id : null;
  const curve = useQuery({
    queryKey: ['response-curve', execution.id, subjectId, variable],
    queryFn: () => client.responseCurve(execution.id, subjectId ?? '', variable),
    enabled: Boolean(subjectId && variable),
  });
  if (!behavior || !point) {
    return (
      <p className="runtime-notice">
        Comportamento do modelo indisponível nesta execução. Execute novamente para obter a função
        estimativa e as elasticidades.
      </p>
    );
  }
  return (
    <section className="runtime-card" aria-label="Comportamento do modelo">
      <h3>Comportamento do modelo</h3>
      <p className="runtime-notice">
        Apoio à análise do modelo (NBR 14653-2, 9.2.1.1 b). Esta seção não marca grau, ponto nem
        requisito do enquadramento como atendido.
      </p>
      <h4>Função estimativa</h4>
      <p>
        <code>{behavior.estimating_function.dependent_scale}</code>
      </p>
      <details>
        <summary>Na escala transformada</summary>
        <code>{behavior.estimating_function.transformed_scale}</code>
      </details>

      <h4>Elasticidade pontual</h4>
      <label>
        Ponto de estimação
        <select value={pointIndex} onChange={e => setPointIndex(Number(e.target.value))}>
          {behavior.elasticity.points.map((item, index) => (
            <option key={index} value={index}>
              {pointLabel(item)}
            </option>
          ))}
        </select>
      </label>
      <p>
        Fórmula {behavior.elasticity.formula}, lida em {pointLabel(point)}
        {point.estimate == null ? '' : ` (estimativa ${formatMoney(point.estimate)})`}. Convenção única:
        outros programas podem usar convenção diferente; variações grandes ficam na
        curva de resposta.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">Variável</th>
              <th scope="col">X no ponto</th>
              <th scope="col">Elasticidade</th>
              <th scope="col">Leitura</th>
            </tr>
          </thead>
          <tbody>
            {regressors.map(key => {
              const reading = point.elasticities[key];
              return (
                <tr key={key}>
                  <th scope="row" className="runtime-row-header">{label(key)}</th>
                  <td>{decimal(point.values[key])}</td>
                  <td>{reading?.value == null ? 'Indisponível' : decimal(reading.value)}</td>
                  <td>
                    {reading?.value == null
                      ? `Indisponível: ${reading?.unavailable_reason ?? 'sem motivo informado.'}`
                      : elasticityReading(label(key), reading.value)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      <h4>Curva de resposta</h4>
      {subjectId ? (
        <label>
          Variável da curva
          <select value={variable} onChange={e => setVariable(e.target.value)}>
            <option value="">Escolha a variável</option>
            {regressors.map(key => (
              <option key={key} value={key}>
                {label(key)}
              </option>
            ))}
          </select>
        </label>
      ) : (
        <p>A curva de resposta exige um avaliando.</p>
      )}
      {curve.isFetching && <p>Calculando a curva…</p>}
      {curve.error && (
        <p role="alert" className="runtime-error">
          {curve.error.message}
        </p>
      )}
      {curve.data && <CurveView curve={curve.data} />}

      <h4>Coerência com o mercado</h4>
      <p className="runtime-notice">
        O veredito é do avaliador. O sistema não o infere pelo sinal do coeficiente.
      </p>
      {regressors.map(key => (
        <VerdictForm
          key={key}
          variable={key}
          label={label(key)}
          execution={execution}
          latest={latest}
          verdicts={document.modelCoherence ?? []}
          editable={editable}
          onSaveVerdicts={onSaveVerdicts}
        />
      ))}
    </section>
  );
}

function CurveView({ curve }: { curve: ResponseCurve }) {
  const rows = curve.points.map(point => ({
    value: point.value,
    estimate: point.estimate,
    low: point.confidence_interval?.low ?? null,
    high: point.confidence_interval?.high ?? null,
  }));
  const subject = curve.points.filter(point => point.is_subject);
  return (
    <>
      <p>
        {curve.variable_label} de {decimal(curve.sample_range.minimum)} a{' '}
        {decimal(curve.sample_range.maximum)} ({curve.discrete ? 'códigos da amostra' : 'faixa amostral'}
        ); demais variáveis em {curve.designation}. IC de {decimal(curve.confidence_level * 100)} %.
      </p>
      <div className="runtime-chart">
        <ResponsiveContainer width="100%" height={280}>
          <ComposedChart data={rows}>
            <CartesianGrid strokeDasharray="3 3" />
            <XAxis type="number" dataKey="value" domain={['dataMin', 'dataMax']} tickFormatter={v => decimal(v)} />
            <YAxis tickFormatter={v => decimal(v, 0)} />
            <Tooltip formatter={v => formatMoney(Number(v))} />
            <Line dataKey="estimate" name="Estimativa" stroke="#087a6b" dot={false} />
            <Line dataKey="low" name="IC inferior" stroke="#8a8a8a" strokeDasharray="4 4" dot={false} />
            <Line dataKey="high" name="IC superior" stroke="#8a8a8a" strokeDasharray="4 4" dot={false} />
            <Scatter
              data={subject.map(point => ({ value: point.value, estimate: point.estimate }))}
              dataKey="estimate"
              name="Avaliando"
              fill="#c2410c"
            />
          </ComposedChart>
        </ResponsiveContainer>
      </div>
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th scope="col">{curve.variable_label}</th>
              <th scope="col">Estimativa</th>
              <th scope="col">IC inferior</th>
              <th scope="col">IC superior</th>
              <th scope="col">Observação</th>
            </tr>
          </thead>
          <tbody>
            {curve.points.map((point, index) => (
              <tr key={index} className={point.is_subject ? 'runtime-highlight' : undefined}>
                <th scope="row" className="runtime-row-header">{decimal(point.value)}</th>
                <td>{formatMoney(point.estimate)}</td>
                <td>{point.confidence_interval ? formatMoney(point.confidence_interval.low) : 'Indisponível'}</td>
                <td>{point.confidence_interval ? formatMoney(point.confidence_interval.high) : 'Indisponível'}</td>
                <td>
                  {[
                    point.is_subject ? 'Avaliando' : '',
                    point.extrapolation
                      ? `Extrapolação (${point.extrapolated_variables.join(', ')})`
                      : '',
                    point.interval_unavailable_reason ?? '',
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {curve.excluded.length > 0 && (
        <ul>
          {curve.excluded.map((item, index) => (
            <li key={index}>
              Ponto {decimal(item.value)} fora da curva: {item.reason}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function VerdictForm({
  variable,
  label,
  execution,
  latest,
  verdicts,
  editable,
  onSaveVerdicts,
}: {
  variable: string;
  label: string;
  execution: Execution;
  latest: Execution | undefined;
  verdicts: readonly CoherenceVerdict[];
  editable: boolean;
  onSaveVerdicts: Props['onSaveVerdicts'];
}) {
  const recorded = verdicts.find(item => item.variable === variable);
  const [verdict, setVerdict] = useState<CoherenceVerdict['verdict']>(
    recorded?.verdict ?? 'coherent',
  );
  const [justification, setJustification] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');
  async function save() {
    if (!execution.resultHash) return;
    setPending(true);
    setError('');
    try {
      const next: CoherenceVerdict = {
        variable,
        verdict,
        justification,
        executionId: execution.id,
        resultHash: execution.resultHash,
      };
      await onSaveVerdicts(
        [...verdicts.filter(item => item.variable !== variable), next],
        `Veredito de coerência de ${label}: ${verdictLabel[verdict]}.`,
      );
      setJustification('');
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Não foi possível registrar o veredito.');
    } finally {
      setPending(false);
    }
  }
  const ready = justification.replace(/\s/g, '').length >= 10;
  const isLatest = Boolean(execution.resultHash) && execution.resultHash === latest?.resultHash;
  return (
    <fieldset disabled={!editable || pending}>
      <legend>{label}</legend>
      {recorded ? (
        <p>
          {verdictLabel[recorded.verdict]}: {recorded.justification}
          {isVerdictCurrent(recorded, latest)
            ? ''
            : ' · Desatualizado: registrado sobre outra execução do modelo.'}
        </p>
      ) : (
        <p>Sem veredito registrado.</p>
      )}
      <label>
        Veredito de {label}
        <select
          value={verdict}
          onChange={e => setVerdict(e.target.value as CoherenceVerdict['verdict'])}
        >
          <option value="coherent">{verdictLabel.coherent}</option>
          <option value="not_coherent">{verdictLabel.not_coherent}</option>
        </select>
      </label>
      <label>
        Justificativa de {label}
        <textarea
          maxLength={4000}
          value={justification}
          onChange={e => setJustification(e.target.value)}
        />
      </label>
      <button onClick={() => void save()} disabled={!ready || !isLatest}>
        {pending ? 'Registrando…' : `Registrar veredito de ${label}`}
      </button>
      {!isLatest && (
        <small>Registre o veredito sobre a regressão concluída mais recente.</small>
      )}
      {error && (
        <p role="alert" className="runtime-error">
          {error}
        </p>
      )}
    </fieldset>
  );
}
