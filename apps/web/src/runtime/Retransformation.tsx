import type {
  LognormalIntervalEvidence,
  RegressionMethodResult,
  RetransformationDescription,
  RuntimeRetransformation,
} from '@aimob/contracts';
import { formatNumeric } from './numeric-format';
import { useState } from 'react';

const money = (value: number) => formatNumeric(value, 2);

type EditorProps = {
  value: RuntimeRetransformation | undefined;
  dependentTransformation: string;
  disabled: boolean;
  onChange: (value: RuntimeRetransformation) => void;
  onRemove: () => void;
};

/**
 * Estimator of Y on the original scale. The lognormal mean is offered only for Y in log or
 * log10 and requires the appraiser's justification of normal and homoscedastic errors.
 */
export function RetransformationEditor(props: EditorProps) {
  const logScale = ['log', 'log10'].includes(props.dependentTransformation);
  const [normal, setNormal] = useState(props.value?.assumptions?.normalErrorJustification ?? '');
  const [variance, setVariance] = useState(
    props.value?.assumptions?.constantVarianceJustification ?? '',
  );
  const method = props.value?.method ?? 'inverse_function';
  return (
    <fieldset disabled={props.disabled} aria-label="Retransformação de Y">
      <legend>Retransformação de Y para a escala original</legend>
      <label>
        Estimador
        <select
          value={method}
          onChange={event => {
            if (event.target.value === 'inverse_function') props.onRemove();
            else
              props.onChange({
                method: 'lognormal_mean',
                assumptions: {
                  normalErrorJustification: normal,
                  constantVarianceJustification: variance,
                },
              });
          }}
        >
          <option value="inverse_function">Inversa simples</option>
          <option value="lognormal_mean" disabled={!logScale}>
            Média lognormal (Y em log)
          </option>
        </select>
      </label>
      {!logScale && <p>A média lognormal exige Y transformada em log ou log10.</p>}
      {method === 'lognormal_mean' && (
        <>
          <label>
            Justificativa da normalidade dos erros
            <textarea
              value={normal}
              onChange={event => setNormal(event.target.value)}
              onBlur={() =>
                props.onChange({
                  method: 'lognormal_mean',
                  assumptions: {
                    normalErrorJustification: normal,
                    constantVarianceJustification: variance,
                  },
                })
              }
            />
          </label>
          <label>
            Justificativa da variância constante dos erros
            <textarea
              value={variance}
              onChange={event => setVariance(event.target.value)}
              onBlur={() =>
                props.onChange({
                  method: 'lognormal_mean',
                  assumptions: {
                    normalErrorJustification: normal,
                    constantVarianceJustification: variance,
                  },
                })
              }
            />
          </label>
          <p>
            A média lognormal não tem IC clássico qualificado; o resultado traz uma região
            conservadora candidata, sem habilitar precisão nem adoção.
          </p>
        </>
      )}
    </fieldset>
  );
}

function LognormalRegion({ evidence }: { evidence: LognormalIntervalEvidence }) {
  return (
    <div>
      <h4>Região candidata da média lognormal (80% nominal, ao menos 80% de cobertura)</h4>
      {evidence.bounds ? (
        <p>
          [{money(evidence.bounds.low)}; {money(evidence.bounds.high)}]
        </p>
      ) : (
        <p>{evidence.unavailable_reason}</p>
      )}
      <p>{evidence.coverage_statement}</p>
      <p>Não habilita precisão nem adoção: {evidence.eligibility.reasons.join(' ')}</p>
    </div>
  );
}

/** Frozen estimand of the execution and, when declared, the candidate lognormal region. */
export function RetransformationEvidence({ result }: { result: RegressionMethodResult }) {
  const details = result.retransformation_details as RetransformationDescription | undefined;
  if (!result.retransformation_contract || !details || !('memory' in details)) return null;
  const regions = (result.projections ?? []).filter(
    projection => projection.lognormal_mean_interval,
  );
  return (
    <section aria-label="Retransformação de Y">
      <h3>Retransformação de Y</h3>
      <p>{details.estimand}</p>
      <p>Fórmula: {details.formula}</p>
      <ul>
        {details.limitations.map(limitation => (
          <li key={limitation}>{limitation}</li>
        ))}
      </ul>
      {regions.map(projection => (
        <div key={projection.subject_property_id ?? projection.designation}>
          {projection.designation && <h4>{projection.designation}</h4>}
          <LognormalRegion evidence={projection.lognormal_mean_interval!} />
        </div>
      ))}
    </section>
  );
}
