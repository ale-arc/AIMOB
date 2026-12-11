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
 * IC80 candidato da média (F5): evidência matemática na referência declarada. Não qualifica a
 * precisão, não habilita adoção pontual ou intervalar e não conclui o laudo.
 */
export function FactorMeanIntervalEvidence({ result }: { result: FactorMeanIntervalResult }) {
  const mean = result.meanInterval;
  const head = result.scope.currentHead;
  const unit = result.preparation.priceBasis.unit;
  return (
    <section className="runtime-card" aria-label="IC80 candidato de fatores">
      <h3>IC80 candidato da média</h3>
      <p>
        {stateLabels[mean.state]}. Nível nominal de 80% da média na referência declarada; a
        cobertura efetiva não está estabelecida.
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
              <th>Componente</th>
              <th>Valor ou motivo</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th>Elementos ativos n</th>
              <td>
                {mean.count} · {mean.activeIds.join(', ')}
              </td>
            </tr>
            <tr>
              <th>Média C ({unit})</th>
              <td>{numeric(mean.center)}</td>
            </tr>
            <tr>
              <th>Desvio-padrão amostral s</th>
              <td>{numeric(mean.sampleStandardDeviation)}</td>
            </tr>
            <tr>
              <th>Graus de liberdade</th>
              <td>{numeric(mean.degreesOfFreedom)}</td>
            </tr>
            <tr>
              <th>Quantil t em 0,90</th>
              <td>{numeric(mean.quantile)}</td>
            </tr>
            <tr>
              <th>Semiamplitude h</th>
              <td>{numeric(mean.halfWidth)}</td>
            </tr>
            <tr>
              <th>IC80 candidato I</th>
              <td>{interval(mean.candidateInterval)}</td>
            </tr>
            <tr>
              <th>Campo B</th>
              <td>{interval(mean.profileBand)}</td>
            </tr>
            <tr>
              <th>Interseção I∩B</th>
              <td>{interval(mean.intersection)}</td>
            </tr>
            <tr>
              <th>Amplitude relativa original do IC</th>
              <td>
                {numeric(mean.originalRelativeWidthPercent)}
                {mean.originalRelativeWidthPercent.state === 'computed' ? '%' : ''}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>A interseção não herda a cobertura de 80% nem melhora o enquadramento do IC original.</p>
      <p>
        Precisão não qualificada: classe numérica candidata {gradeLabel(mean.precision.candidateGrade)}
        ; grau qualificado ausente. {mean.precision.reason}
      </p>
      <p>Fundamentação pendente: {mean.foundation.reason}</p>
      <p>Adoção pontual e intervalar bloqueadas; o laudo não conclui a partir deste resultado.</p>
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
