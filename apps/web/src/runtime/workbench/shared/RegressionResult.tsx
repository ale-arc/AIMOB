import type { ReactNode } from 'react';
import type { RegressionMethodResult, RuntimeDocument, RuntimeExecution } from '@aimob/contracts';
import { regressionPresentation } from '@aimob/contracts';
import { signLabel } from '../../variable-catalog';
import { ComplementaryDiagnostics } from '../../ComplementaryDiagnostics';
import { ConversionList } from './ConversionList';
import { DiagnosticOccurrences } from './DiagnosticOccurrences';
import { displayDigits, format } from './format';
import { diagnosticLabel, diagnosticStatus } from './labels';

/** Diagnósticos exibidos em tabela pela área de saneamento, nunca como JSON. */
const examinedByElement = new Set(['outliers', 'influence', 'multicollinearity']);

export function RegressionResult({
  result,
  document,
  conversions,
  signChecks,
  sanitation,
}: {
  result: RegressionMethodResult;
  document: RuntimeDocument;
  conversions: RuntimeExecution['conversions'];
  signChecks: RuntimeExecution['signChecks'];
  sanitation: ReactNode;
}) {
  const { coefficients, projections, diagnostics } = regressionPresentation(result);
  const digits = displayDigits(document.dependent);
  return (
    <>
      <div className="runtime-metrics">
        {[
          ['R² ajustado', result.adjusted_r_squared],
          ['R²', result.r_squared],
          ['Observações', result.observation_count],
          ['p global', result.model_p_value],
        ].map(([label, value]) => (
          <div key={String(label)}>
            <span>{String(label)}</span>
            <strong>{format(value)}</strong>
          </div>
        ))}
      </div>
      <h3>Coeficientes e inferência</h3>
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th>Parâmetro</th>
              <th>Estimativa</th>
              <th>Erro padrão</th>
              <th>p</th>
              <th>Sinal declarado</th>
            </tr>
          </thead>
          <tbody>
            {coefficients.map(coefficient => {
              const declared = document.variables.find(v => v.key === coefficient.key)?.expectedSign;
              const check = signChecks?.find(c => c.variable === coefficient.key);
              return (
                <tr key={coefficient.key}>
                  <td>{coefficient.key}</td>
                  <td>{format(coefficient.estimate)}</td>
                  <td>{format(coefficient.standardError)}</td>
                  <td>{format(coefficient.pValue)}</td>
                  <td>
                    {declared ? signLabel[declared] : '—'}
                    {check && (check.unavailableReason ? ` · indeterminado: ${check.unavailableReason}` : check.agrees ? ' · concorda' : ' · diverge')}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="runtime-variables-lead">
        A concordância de sinal é informativa (escala original): não bloqueia nem pontua o modelo.
      </p>
      <ConversionList document={document} conversions={conversions} />
      <h3>Projeções por avaliando</h3>
      {projections.map((projection, index) => (
        <div className="runtime-projection" key={index}>
          <strong>{String(projection.designation)}</strong>
          <span>Estimativa: {format(projection.point_estimate, digits)}</span>
          {projection.confidence_interval ? (
            <span>
              IC: {format(projection.confidence_interval.low, digits)} a{' '}
              {format(projection.confidence_interval.high, digits)}
            </span>
          ) : (
            <span>IC indisponível: {projection.interval_unavailable_reason}</span>
          )}
          {projection.prediction_interval ? (
            <span>
              IP: {format(projection.prediction_interval.low, digits)} a{' '}
              {format(projection.prediction_interval.high, digits)}
            </span>
          ) : (
            <span>IP indisponível{projection.interval_unavailable_reason ? `: ${projection.interval_unavailable_reason}` : ''}</span>
          )}
          <small>{String(projection.subject_property_id)}</small>
        </div>
      ))}
      {sanitation}
      <h3>Diagnósticos</h3>
      {diagnostics.map(({ name, status, details }) => (
        <details key={name}>
          <summary>
            {diagnosticLabel[name] ?? name} · {diagnosticStatus[String(status)] ?? 'Disponível'}
          </summary>
          {name === 'outliers' || name === 'influence' ? (
            <DiagnosticOccurrences result={result} name={name} />
          ) : examinedByElement.has(name) ? (
            <p>VIF por regressora na tabela de coerência da área de saneamento.</p>
          ) : (
            <pre className="runtime-json">{JSON.stringify(details, null, 2)}</pre>
          )}
        </details>
      ))}
      <ComplementaryDiagnostics result={result} />
      <p className="runtime-notice">
        O enquadramento é candidato. Caracterização, evidências e extrapolação exigem conferência
        profissional; o sistema não declara homologação automática.
      </p>
      <details>
        <summary>Memória estatística completa</summary>
        <pre className="runtime-json">
          {JSON.stringify(
            {
              anova: result.anova,
              descriptive: result.descriptive_statistics,
              correlations: result.correlation_matrix,
              frequencies: result.frequency_distributions,
              fit: result.fit_statistics,
              projections: result.projections,
              compliance: result.compliance,
            },
            null,
            2,
          )}
        </pre>
      </details>
    </>
  );
}
