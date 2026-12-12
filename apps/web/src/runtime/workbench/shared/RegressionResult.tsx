import type { ReactNode } from 'react';
import type { RegressionMethodResult, RuntimeDocument, RuntimeExecution } from '@aimob/contracts';
import { regressionPresentation } from '@aimob/contracts';
import { signLabel } from '../../variable-catalog';
import { ComplementaryDiagnostics } from '../../ComplementaryDiagnostics';
import { ConversionList } from './ConversionList';
import { DiagnosticOccurrences } from './DiagnosticOccurrences';
import { displayDigits } from './format';
import { diagnosticLabel, diagnosticStatus } from './labels';
import { PublishedFields } from '../../PublishedFields';
import { formatNumeric, formatOrReason } from '../../numeric-format';

const MODEL_P_UNPUBLISHED = 'valor-p global não publicado pelo motor';

/** Why the engine left a regression field out (`numeric_availability`), when it said so. */
const numericUnavailableReason = (result: RegressionMethodResult, field: string): string | null => {
  const availability = (result.diagnostics as Record<string, unknown> | undefined)?.numeric_availability as
    | { unavailable_reason?: unknown; fields?: unknown }
    | undefined;
  const fields = Array.isArray(availability?.fields) ? availability.fields : [];
  const reason = availability?.unavailable_reason;
  return fields.includes(field) && typeof reason === 'string' && reason.trim() ? reason : null;
};

/** Seções da memória estatística completa, cada uma em sua tabela rotulada. */
const statisticalMemory = (result: RegressionMethodResult): [string, unknown][] => [
  ['ANOVA', result.anova],
  ['Estatísticas descritivas', result.descriptive_statistics],
  ['Correlações', result.correlation_matrix],
  ['Distribuições de frequência', result.frequency_distributions],
  ['Ajuste', result.fit_statistics],
  ['Projeções', result.projections],
  ['Enquadramento', result.compliance],
];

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
        {(
          [
            ['R² ajustado', formatNumeric(result.adjusted_r_squared, 4)],
            ['R²', formatNumeric(result.r_squared, 4)],
            ['Observações', formatNumeric(result.observation_count, 4)],
            [
              'p global',
              formatOrReason(
                result.model_p_value,
                numericUnavailableReason(result, 'model_p_value') ?? MODEL_P_UNPUBLISHED,
                4,
              ),
            ],
          ] as const
        ).map(([label, text]) => (
          <div key={label}>
            <span>{label}</span>
            <strong>{text}</strong>
          </div>
        ))}
      </div>
      <h3>Coeficientes e inferência</h3>
      <div className="runtime-table-wrap">
        <table aria-label="Coeficientes e inferência">
          <thead>
            <tr>
              <th scope="col">Parâmetro</th>
              <th scope="col">Estimativa</th>
              <th scope="col">Erro padrão</th>
              <th scope="col">p</th>
              <th scope="col">Sinal declarado</th>
            </tr>
          </thead>
          <tbody>
            {coefficients.map(coefficient => {
              const declared = document.variables.find(v => v.key === coefficient.key)?.expectedSign;
              const check = signChecks?.find(c => c.variable === coefficient.key);
              return (
                <tr key={coefficient.key}>
                  <th scope="row">{coefficient.key}</th>
                  <td>{formatOrReason(coefficient.estimate, 'estimativa não publicada pelo motor', 4)}</td>
                  <td>{formatOrReason(coefficient.standardError, 'erro padrão não publicado pelo motor', 4)}</td>
                  <td>{formatOrReason(coefficient.pValue, 'valor-p não publicado pelo motor', 4)}</td>
                  <td>
                    {declared ? signLabel[declared] : 'Sem sinal declarado'}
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
          <span>Estimativa: {formatNumeric(projection.point_estimate, digits)}</span>
          {projection.confidence_interval ? (
            <span>
              IC: {formatNumeric(projection.confidence_interval.low, digits)} a{' '}
              {formatNumeric(projection.confidence_interval.high, digits)}
            </span>
          ) : (
            <span>IC indisponível: {projection.interval_unavailable_reason}</span>
          )}
          {projection.prediction_interval ? (
            <span>
              IP: {formatNumeric(projection.prediction_interval.low, digits)} a{' '}
              {formatNumeric(projection.prediction_interval.high, digits)}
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
            <PublishedFields
              caption={`Detalhes publicados · ${diagnosticLabel[name] ?? name}`}
              value={details}
            />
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
        {statisticalMemory(result).map(([caption, value]) => (
          <PublishedFields key={caption} caption={caption} value={value} />
        ))}
      </details>
    </>
  );
}
