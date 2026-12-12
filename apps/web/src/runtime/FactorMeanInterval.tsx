import type { FactorMeanIntervalResult } from '@aimob/contracts';
import { formatNumeric } from './numeric-format';

type Mean = FactorMeanIntervalResult['meanInterval'];

function numeric(component: Mean['center']) {
  return component.state === 'computed'
    ? formatNumeric(component.value, 8)
    : `Indisponível: ${component.reason}`;
}

function interval(component: Mean['profileBand']) {
  return component.state === 'computed' && component.lower !== null && component.upper !== null
    ? `[${formatNumeric(component.lower, 8)}; ${formatNumeric(component.upper, 8)}]`
    : `Indisponível: ${component.reason ?? 'motivo não publicado'}`;
}

const stateLabels: Record<Mean['state'], string> = {
  computed_limited: 'Calculado como evidência limitada',
  input_unavailable: 'Insumos indisponíveis',
  insufficient: 'Amostra insuficiente',
  degenerate: 'Dispersão degenerada',
  numerically_unavailable: 'Componente numérico indisponível',
};

const gradeLabel = (grade: Mean['precision']['candidateGrade']) =>
  grade === 'not_enquadrado' ? 'Não enquadrado' : (grade ?? 'Ausente');

/**
 * IC80 da média (F5): evidência matemática na referência declarada. Só quando o motor o
 * qualificou no escopo do estudo (#47) mostra a precisão pela amplitude de I e a adoção central;
 * fora dele, e em todo resultado 1.0.0, segue evidência sem precisão, adoção ou conclusão.
 */
export function FactorMeanIntervalEvidence({ result }: { result: FactorMeanIntervalResult }) {
  const mean = result.meanInterval;
  const qualification = result.scientificQualification;
  const qualified = result.eligibility.reportConclusion;
  const head = result.scope.currentHead;
  const unit = result.preparation.priceBasis.unit;
  return (
    <section className="runtime-card" aria-label="IC80 candidato de fatores">
      <h3>IC80 candidato da média</h3>
      <p>
        {stateLabels[mean.state]}. Nível nominal de 80% da média na referência declarada;{' '}
        {qualified
          ? qualification.coverage === 'nominal'
            ? 'cobertura nominal qualificada no escopo do estudo.'
            : 'cobertura condicional: exclusões na mesma amostra afastam a cobertura nominal.'
          : 'a cobertura efetiva não está estabelecida.'}
      </p>
      <p>
        Família {result.family_ref.familyId} {result.family_ref.familyVersion} · contrato{' '}
        {result.mean_interval_contract.version} · motor {result.engine_version}.
      </p>
      <p>
        Referência: {result.preparation.reference.designation}.{' '}
        {mean.target.correspondence === 'declared_same_property'
          ? 'Mesmo imóvel declarado.'
          : 'Paradigma com passagem não qualificada.'}{' '}
        Conversão não realizada.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Componentes do IC80 candidato</caption>
          <thead>
            <tr>
              <th scope="col">Componente</th>
              <th scope="col">Valor ou motivo</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Elementos ativos n</th>
              <td>
                {mean.count} · {mean.activeIds.join(', ')}
              </td>
            </tr>
            <tr>
              <th scope="row">Média C ({unit})</th>
              <td>{numeric(mean.center)}</td>
            </tr>
            <tr>
              <th scope="row">Desvio-padrão amostral s</th>
              <td>{numeric(mean.sampleStandardDeviation)}</td>
            </tr>
            <tr>
              <th scope="row">Graus de liberdade</th>
              <td>{numeric(mean.degreesOfFreedom)}</td>
            </tr>
            <tr>
              <th scope="row">Quantil t em 0,90</th>
              <td>{numeric(mean.quantile)}</td>
            </tr>
            <tr>
              <th scope="row">Semiamplitude h</th>
              <td>{numeric(mean.halfWidth)}</td>
            </tr>
            <tr>
              <th scope="row">IC80 candidato I</th>
              <td>{interval(mean.candidateInterval)}</td>
            </tr>
            <tr>
              <th scope="row">Campo B</th>
              <td>{interval(mean.profileBand)}</td>
            </tr>
            <tr>
              <th scope="row">Interseção I∩B</th>
              <td>{interval(mean.intersection)}</td>
            </tr>
            <tr>
              <th scope="row">Amplitude relativa original do IC</th>
              <td>
                {numeric(mean.originalRelativeWidthPercent)}
                {mean.originalRelativeWidthPercent.state === 'computed' ? '%' : ''}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>A interseção não herda a cobertura de 80% nem melhora o enquadramento do IC original.</p>
      {qualified ? (
        <p>
          Precisão qualificada pela amplitude de I: grau {gradeLabel(mean.precision.qualifiedGrade)}.{' '}
          {mean.precision.reason}
        </p>
      ) : (
        <p>
          Precisão não qualificada: classe numérica candidata {gradeLabel(mean.precision.candidateGrade)}
          ; grau qualificado ausente. {mean.precision.reason}
        </p>
      )}
      <p>Fundamentação pendente: {mean.foundation.reason}</p>
      {!qualified && (
        <p>Adoção pontual e intervalar bloqueadas; o laudo não conclui a partir deste resultado.</p>
      )}
      {(qualification.limitations ?? []).length > 0 && (
        <ul aria-label="Limitações do IC80">
          {qualification.limitations?.map(limitation => (
            <li key={limitation}>{limitation}</li>
          ))}
        </ul>
      )}
      <ul>
        {result.eligibility.reasons.map(reason => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
      <p>
        Amostra confirmada na revisão {head.revision}. Atos individuais no escopo:{' '}
        {result.scope.actRefs.length}; recibos: {result.scope.receiptRefs.length}.
      </p>
    </section>
  );
}
