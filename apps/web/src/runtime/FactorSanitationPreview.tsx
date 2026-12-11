import type { FactorSanitationPreviewResult } from '@aimob/contracts';
import { FactorHomogenizationEvidence } from './FactorHomogenization';
import { formatNumeric } from './numeric-format';

type Stop = FactorSanitationPreviewResult['preview']['state'];
type Round = FactorSanitationPreviewResult['preview']['rounds'][number];

const stopLabels: Record<Stop, string> = {
  criterion_met: 'Critério atendido nesta prévia',
  operational_floor: 'Parada por piso operacional',
  insufficient: 'Conjunto insuficiente',
  degenerate: 'Critério não examinável: dispersão zero',
  numerically_unavailable: 'Matemática indisponível',
  input_unavailable: 'Entradas indisponíveis',
  operational_limit: 'Parada por limite operacional',
};
const decisionLabels: Record<Round['decision'], string> = {
  remove_simulated: 'Retirada apenas simulada',
  retain: 'Candidato mantido na simulação',
  not_examined: 'Não examinado',
};

function expectedCount({ expectedCount: count }: Round): string {
  if (count.state === 'computed') return formatNumeric(count.value);
  const label = count.state === 'not_examined' ? 'Não examinado' : 'Indisponível';
  return count.reason ? `${label}: ${count.reason}` : label;
}

/** Read-only Chauvenet trajectory (F3) over the frozen homogenization. It never approves the
 * sample, confirms exclusions or enables acts, interval, precision or adoption. */
export function FactorSanitationPreviewEvidence({
  result,
}: {
  result: FactorSanitationPreviewResult;
}) {
  const { preview, criterion_ref: criterion } = result;
  return (
    <>
      <section className="runtime-card">
        <h3>Prévia de Chauvenet</h3>
        <p>{stopLabels[preview.state]}</p>
        {preview.reasons.map(reason => (
          <p key={reason}>{reason}</p>
        ))}
        <p className="runtime-notice">
          A prévia não aprova a amostra, não confirma exclusões ou reintroduções e não habilita
          atos, IC, precisão ou adoção. A qualificação científica desta variante candidata
          permanece não estabelecida.
        </p>
        <p>
          O piso três é uma convenção operacional versionada; alcançar esse piso, ter dispersão
          zero ou parar por limite não prova aptidão da amostra. O limite da consulta é de 64
          rodadas e 100.000 entradas de identificadores, sem retirada adicional ao atingir o
          limite.
        </p>
        <p>
          Critério: {criterion.criterionId} · versão {criterion.criterionVersion} ·{' '}
          {criterion.criterionHash}.
        </p>
        <p>
          Amostra congelada: {preview.initialState.canonicalSampleHash}. Conjunto inicial:{' '}
          {preview.initialState.rows.map(row => row.elementId).join(', ') || 'nenhum'}. Conjunto
          final apenas simulado: {preview.finalIds.join(', ') || 'nenhum'}.
        </p>
        <div className="runtime-table-wrap">
          <table>
            <caption>Rodadas da prévia de Chauvenet</caption>
            <thead>
              <tr>
                <th>Rodada</th>
                <th>Entrada congelada</th>
                <th>n</th>
                <th>Média</th>
                <th>Variância amostral</th>
                <th>Desvio padrão amostral</th>
                <th>Candidato e afastamento</th>
                <th>z do candidato</th>
                <th>z crítico</th>
                <th>Contagem esperada</th>
                <th>Decisão simulada</th>
                <th>Parada</th>
                <th>Saída simulada</th>
              </tr>
            </thead>
            <tbody>
              {preview.rounds.map(round => (
                <tr key={round.index}>
                  <td>{round.index}</td>
                  <td>{round.inputIds.join(', ') || 'nenhum'}</td>
                  <td>{round.count}</td>
                  <td>{formatNumeric(round.mean)}</td>
                  <td>{formatNumeric(round.sampleVariance)}</td>
                  <td>{formatNumeric(round.sampleStandardDeviation)}</td>
                  <td>
                    {round.candidate ? (
                      <>
                        {round.candidate.elementId} · posição canônica{' '}
                        {round.candidate.canonicalPosition}
                        <p>
                          Preço {formatNumeric(round.candidate.value)} · afastamento{' '}
                          {formatNumeric(round.candidate.distance)}
                        </p>
                      </>
                    ) : (
                      'Não examinado'
                    )}
                  </td>
                  <td>{formatNumeric(round.z)}</td>
                  <td>{formatNumeric(round.criticalZ)}</td>
                  <td>{expectedCount(round)}</td>
                  <td>{decisionLabels[round.decision]}</td>
                  <td>{round.stopReason ? stopLabels[round.stopReason] : 'Prossegue na simulação'}</td>
                  <td>{round.outputIds.join(', ') || 'nenhum'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p>
          z mede o afastamento padronizado, z crítico é seu limiar e contagem esperada é outra
          grandeza. A decisão publicada pelo motor é preservada; os números apresentados não
          decidem uma retirada.
        </p>
        {[...result.scientificQualification.reasons, ...result.eligibility.reasons].map(reason => (
          <p key={reason}>{reason}</p>
        ))}
        <details>
          <summary>Identidade e memória integral da prévia</summary>
          <p>
            Contrato da prévia {result.sanitation_preview_contract.version} ·{' '}
            {result.sanitation_preview_contract.sha256} · motor {result.engine_version} · entrada{' '}
            {result.input_hash}. Estado inicial {preview.initialStateHash} · estado final{' '}
            {preview.finalStateHash}.
          </p>
          <pre className="runtime-json">{JSON.stringify(result, null, 2)}</pre>
        </details>
      </section>
      <FactorHomogenizationEvidence result={result.homogenizationEvidence} />
    </>
  );
}
