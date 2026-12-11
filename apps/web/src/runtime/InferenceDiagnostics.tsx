import type { RegressionMethodResult } from '@aimob/contracts';

type Json = unknown;

function field(value: Json, ...path: string[]): Json {
  for (const key of path) {
    if (value === null || typeof value !== 'object' || Array.isArray(value)) return undefined;
    value = (value as Record<string, Json>)[key];
  }
  return value;
}
const number = (value: Json) =>
  typeof value === 'number' ? value.toLocaleString('pt-BR', { maximumFractionDigits: 6 }) : '—';
const text = (value: Json) => (typeof value === 'string' ? value : undefined);

const comparisonLabel: Record<string, string> = {
  agreement: 'Concordância',
  divergence: 'Divergência',
  inconclusive: 'Inconclusivo',
};

function Reading({
  title,
  test,
  pKey = 'p_value',
}: {
  title: string;
  test: Json;
  pKey?: string;
}) {
  const reason =
    text(field(test, 'unavailable_reason')) ??
    text(field(test, 'reason')) ??
    text(field(test, 'inferential_unavailable_reason'));
  const status = field(test, 'execution_status') ?? field(test, 'executionStatus');
  const completed = status === 'completed';
  const numerator = field(test, 'dfNumerator');
  const freedom =
    numerator === undefined
      ? number(field(test, 'degrees_of_freedom'))
      : `${number(numerator)}; ${number(field(test, 'dfDenominator'))}`;
  return (
    <tr>
      <th scope="row">{title}</th>
      <td>{number(field(test, 'statistic'))}</td>
      <td>{number(field(test, pKey))}</td>
      <td>{freedom}</td>
      <td>{completed ? 'Calculado' : (reason ?? 'Não calculado')}</td>
    </tr>
  );
}

const decisionLabel: Record<string, string> = {
  rejected: 'rejeita a ausência de autocorrelação de primeira ordem',
  not_rejected: 'não rejeita a ausência de autocorrelação de primeira ordem',
};

/**
 * Breusch-Godfrey LM(1) qualified by the reference campaign (diagnostics contract 1.1.0). It
 * carries a p-value only in the admitted serial scope; elsewhere it shows the frozen reason.
 */
function QualifiedBreuschGodfrey({ test }: { test: Json }) {
  const decision = text(field(test, 'conditional_hypothesis_result'));
  return (
    <section aria-label="Teste inferencial de autocorrelação">
      <h4>Breusch-Godfrey LM(1) — teste inferencial qualificado</h4>
      {field(test, 'execution_status') === 'completed' ? (
        <p>
          Estatística {number(field(test, 'statistic'))}; valor-p {number(field(test, 'p_value'))}{' '}
          (qui-quadrado, 1 grau de liberdade); alpha serial{' '}
          {number(field(test, 'significance_level'))}: o teste{' '}
          {(decision && decisionLabel[decision]) ?? decision}. Não rejeição não comprova
          independência.
        </p>
      ) : (
        <p>Sem valor-p: {text(field(test, 'unavailable_reason')) ?? 'escopo serial não admitido.'}</p>
      )}
    </section>
  );
}

/**
 * Complementary diagnostics of a frozen regression (DW descriptive, BG, Koenker BP, White and
 * the robust Wald F). Every reading but the qualified BG LM(1) is conditional mathematics: the
 * panel never presents them as qualified inference, and an absent reading is never shown as
 * agreement.
 */
export function InferenceDiagnosticsPanel({ result }: { result: RegressionMethodResult }) {
  if (!result.diagnostics_contract) return null;
  const variance = field(result.diagnostics, 'homoscedasticity', 'details', 'tests');
  const serial = field(result.diagnostics, 'autocorrelation', 'details', 'tests');
  const estimator = text(field(result.robust_inference, 'referenceEstimator')) ?? 'HC3';
  const joint = field(result.robust_inference, 'estimators', estimator, 'jointTest');
  const comparison = field(result.compliance, 'robust_comparison');
  const modelStatus = text(field(comparison, 'model_status'));
  const dw = field(serial, 'durbin_watson');
  const bg = field(serial, 'breusch_godfrey');
  const qualified = field(bg, 'qualification') === 'established_by_reference_campaign';
  return (
    <section aria-label="Diagnósticos complementares">
      <h3>Diagnósticos complementares</h3>
      <p>
        Leituras matemáticas condicionais (protocolo {result.diagnostics_contract.version}); não
        estabelecem qualificação estatística e dependem da conferência profissional.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <thead>
            <tr>
              <th>Leitura</th>
              <th>Estatística</th>
              <th>p candidato</th>
              <th>Graus de liberdade</th>
              <th>Situação</th>
            </tr>
          </thead>
          <tbody>
            <Reading title="Breusch-Pagan (Koenker, studentizado)" test={field(variance, 'breusch_pagan')} />
            <Reading title="White (auxiliar quadrática completa)" test={field(variance, 'white')} />
            {!qualified && (
              <Reading title="Breusch-Godfrey (ordem 1)" test={bg} pKey="candidate_p_value" />
            )}
            <Reading title={`F de Wald robusto (${estimator})`} test={joint} pKey="pValue" />
          </tbody>
        </table>
      </div>
      {qualified && <QualifiedBreuschGodfrey test={bg} />}
      <p>
        Durbin-Watson descritivo: {number(field(dw, 'statistic'))}
        {text(field(dw, 'inferential_unavailable_reason')) &&
          ` — ${text(field(dw, 'inferential_unavailable_reason'))}`}
      </p>
      {modelStatus && (
        <p>
          Significância global clássica × robusta ({estimator}):{' '}
          {comparisonLabel[modelStatus] ?? modelStatus}
          {text(field(comparison, 'model_reason')) && ` — ${text(field(comparison, 'model_reason'))}`}
        </p>
      )}
    </section>
  );
}
