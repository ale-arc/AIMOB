import type {
  ComplementaryDiagnostics as Complement,
  MethodJson,
  RegressionMethodResult,
} from '@aimob/contracts';

/** Diagnóstico complementar (#725): só formata o que o motor calculou; não decide nada. */

const decimal = (value: number | null | undefined, digits: number) =>
  value == null || !Number.isFinite(value)
    ? null
    : value.toLocaleString('pt-BR', { minimumFractionDigits: digits, maximumFractionDigits: digits });

const percent = (value: number | null | undefined) => {
  const text = decimal(value, 1);
  return text == null ? null : `${text} %`;
};

const Unavailable = ({ reason }: { reason: string | null | undefined }) => (
  <span>Indisponível{reason ? `: ${reason}` : ''}</span>
);

const CONSTANT = 'variável sem variação na amostra';

type NormalityTest = { statistic: number | null; pValue: number | null; message: string | null };

/** Lê um campo de um objeto JSON do resultado sem presumir sua forma. */
function field(json: MethodJson | undefined, key: string): MethodJson | undefined {
  return json && typeof json === 'object' && !Array.isArray(json)
    ? (json as Readonly<Record<string, MethodJson>>)[key]
    : undefined;
}
const numberField = (json: MethodJson | undefined, key: string) => {
  const value = field(json, key);
  return typeof value === 'number' ? value : null;
};

function normalityTest(result: RegressionMethodResult): NormalityTest {
  const entry = result.diagnostics.normality;
  const message = field(entry, 'message');
  return {
    statistic: numberField(entry, 'statistic'),
    pValue: numberField(entry, 'p_value'),
    message: typeof message === 'string' ? message : null,
  };
}

function NormalityBands({
  bands,
  test,
}: {
  bands: Complement['normality_bands'];
  test: NormalityTest;
}) {
  return (
    <>
      <h4>Normalidade dos resíduos padronizados</h4>
      {!bands.available && <Unavailable reason={bands.unavailable_reason} />}
      <div className="runtime-table-wrap">
        <table aria-label="Normalidade por faixas">
          <thead>
            <tr>
              <th scope="col">Faixa</th>
              <th scope="col">Resíduos na faixa</th>
              <th scope="col">Observado</th>
              <th scope="col">Normal</th>
            </tr>
          </thead>
          <tbody>
            {bands.bands.map(band => (
              <tr key={band.limit}>
                <th scope="row" className="runtime-row-header">±{decimal(band.limit, band.limit % 1 === 0 ? 0 : 2)}</th>
                <td>{band.count == null ? 'Indisponível' : `${band.count} de ${bands.total}`}</td>
                <td>{percent(band.observed_percent) ?? 'Indisponível'}</td>
                <td>{percent(band.theoretical_percent)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p>
        D&apos;Agostino-Pearson:{' '}
        {test.statistic == null ? (
          <Unavailable reason={test.message} />
        ) : (
          <span>
            K² = {decimal(test.statistic, 4)}; p = {decimal(test.pValue, 4)}
          </span>
        )}
      </p>
      <p className="runtime-notice">
        Resíduo padronizado é o resíduo da escala transformada dividido pelo desvio-padrão da
        regressão (NBR 14653-2:2011, A.2.1.2 c). Outros programas podem truncar os percentuais
        observados para inteiros (70, 88 e 97 em vez de 70,6, 88,2 e 97,1). A comparação não declara atendimento: o
        veredito sobre a normalidade é do avaliador.
      </p>
    </>
  );
}

function Correlations({
  correlations,
  partial,
}: {
  correlations: Complement['correlations'];
  partial: RegressionMethodResult['partial_correlation_matrix'];
}) {
  const [dependent, ...independents] = correlations.variables;
  const high = new Set(
    correlations.high_pairs.flatMap(pair => [
      `${pair.first}|${pair.second}`,
      `${pair.second}|${pair.first}`,
    ]),
  );
  // O motor só deixa a correlação isolada vazia quando uma das variáveis é constante.
  const cell = (value: number | null | undefined, reason: string | null = CONSTANT) =>
    value == null ? <Unavailable reason={reason} /> : decimal(value, 4);
  return (
    <>
      <h4>Matriz de correlações isoladas (escala transformada)</h4>
      <div className="runtime-table-wrap">
        <table aria-label="Correlações isoladas">
          <thead>
            <tr>
              <th scope="col">Variável</th>
              {correlations.variables.map(name => (
                <th scope="col" key={name}>{name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {correlations.variables.map(row => (
              <tr key={row}>
                <th scope="row">{row}</th>
                {correlations.variables.map(column => {
                  const value = correlations.isolated[row]?.[column];
                  return (
                    <td key={column}>
                      {high.has(`${row}|${column}`) ? (
                        <mark title="|r| > 0,80 entre independentes (A.2.1.5.2)">
                          {cell(value)}
                        </mark>
                      ) : (
                        cell(value)
                      )}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {correlations.high_pairs.length > 0 && (
        <p className="runtime-notice" role="note">
          Alerta de multicolinearidade (NBR 14653-2:2011, A.2.1.5.2): |r| acima de{' '}
          {decimal(correlations.high_threshold, 2)} entre{' '}
          {correlations.high_pairs
            .map(pair => `${pair.first} e ${pair.second} (${decimal(pair.value, 4)})`)
            .join('; ')}
          . O alerta pede investigação e não altera o enquadramento.
        </p>
      )}
      <h4>Correlação de cada regressora com {dependent}</h4>
      <div className="runtime-table-wrap">
        <table aria-label="Correlações com a variável dependente">
          <thead>
            <tr>
              <th scope="col">Regressora</th>
              <th scope="col">Isolada</th>
              <th scope="col">Parcial (demais regressoras controladas)</th>
            </tr>
          </thead>
          <tbody>
            {independents.map(name => (
              <tr key={name}>
                <th scope="row" className="runtime-row-header">{name}</th>
                <td>{cell(correlations.isolated[dependent ?? '']?.[name])}</td>
                <td>
                  {cell(partial?.[dependent ?? '']?.[name], correlations.partial_unavailable_reason)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}

function EstimateScaleFit({
  fit,
  result,
}: {
  fit: Complement['estimate_scale_fit'];
  result: RegressionMethodResult;
}) {
  const sd = numberField(result.fit_statistics, 'residual_standard_error');
  const estimate = (value: number | null, digits: number) =>
    fit.available ? (decimal(value, digits) ?? 'Indisponível') : 'Indisponível';
  return (
    <>
      <h4>Ajuste na escala da regressão e na escala da estimativa</h4>
      <p className="runtime-notice">
        Quadro da escala da estimativa: descritivo — não é o R² do modelo e não entra no grau.
      </p>
      {!fit.available && <Unavailable reason={fit.unavailable_reason} />}
      <div className="runtime-table-wrap">
        <table aria-label="Ajuste nas duas escalas">
          <thead>
            <tr>
              <th scope="col">Grandeza</th>
              <th scope="col">Escala da regressão</th>
              <th scope="col">Escala da estimativa (Y)</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row" className="runtime-row-header">Coeficiente de determinação (R²)</th>
              <td>{decimal(result.r_squared, 4)}</td>
              <td>{estimate(fit.r_squared, 4)}</td>
            </tr>
            <tr>
              <th scope="row" className="runtime-row-header">Coeficiente de correlação</th>
              <td>{decimal(result.multiple_correlation_coefficient, 4)}</td>
              <td>
                {fit.available && fit.correlation == null ? (
                  // Contrato: com o quadro disponível, só falta a raiz quando o R² é negativo.
                  <Unavailable reason="R² negativo na escala da estimativa, sem raiz real" />
                ) : (
                  estimate(fit.correlation, 4)
                )}
              </td>
            </tr>
            <tr>
              <th scope="row" className="runtime-row-header">Desvio-padrão (n − p = {fit.degrees_of_freedom} graus de liberdade)</th>
              <td>{decimal(sd, 4) ?? 'Indisponível'}</td>
              <td>{estimate(fit.standard_deviation, 2)}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </>
  );
}

export function ComplementaryDiagnostics({ result }: { result: RegressionMethodResult }) {
  const complement = result.complementary_diagnostics;
  if (!complement) return null;
  return (
    <section aria-label="Diagnóstico complementar">
      <h3>Diagnóstico complementar</h3>
      <NormalityBands bands={complement.normality_bands} test={normalityTest(result)} />
      <Correlations
        correlations={complement.correlations}
        partial={result.partial_correlation_matrix}
      />
      <EstimateScaleFit fit={complement.estimate_scale_fit} result={result} />
      <p className="runtime-notice">
        Nenhuma grandeza desta seção alimenta o grau, a compliance ou o enquadramento.
      </p>
    </section>
  );
}
