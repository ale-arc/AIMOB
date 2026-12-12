import type { FactorSanitationPreviewResult } from '@aimob/contracts';
import { FactorHomogenizationEvidence } from './FactorHomogenization';
import { FactorPreparationMemory, IdentityTable } from './FactorFrozenMemory';
import {
  contractText,
  eligibilityText,
  QUALIFICATION_NOT_ESTABLISHED,
  textKeysText,
  unitsOf,
  unitsText,
} from './factor-labels';
import { isRecord, sameJson } from './json-read';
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
  // Open fields the preview carries beyond its schema; shown when present, never invented.
  const units = unitsOf(result.attribute_units);
  const contract = result.homogenization_contract;
  const homogenizationContract =
    isRecord(contract) && typeof contract.version === 'string' && typeof contract.sha256 === 'string'
      ? contractText({ version: contract.version, sha256: contract.sha256 })
      : undefined;
  const samePreparation = sameJson(
    result.preparation,
    result.homogenizationEvidence.preparation,
  );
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
                <th scope="col">Rodada</th>
                <th scope="col">Entrada congelada</th>
                <th scope="col">n</th>
                <th scope="col">Média</th>
                <th scope="col">Variância amostral</th>
                <th scope="col">Desvio padrão amostral</th>
                <th scope="col">Candidato e afastamento</th>
                <th scope="col">z do candidato</th>
                <th scope="col">z crítico</th>
                <th scope="col">Contagem esperada</th>
                <th scope="col">Decisão simulada</th>
                <th scope="col">Parada</th>
                <th scope="col">Saída simulada</th>
              </tr>
            </thead>
            <tbody>
              {preview.rounds.map(round => (
                <tr key={round.index}>
                  <th scope="row" className="runtime-row-header">{round.index}</th>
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
          <IdentityTable
            caption="Identidade da prévia"
            rows={[
              ['Contrato da prévia', contractText(result.sanitation_preview_contract)],
              [
                'Critério',
                `${criterion.criterionId} · versão ${criterion.criterionVersion} · ${criterion.criterionHash}`,
              ],
              ['Contrato de fontes', contractText(result.sources_contract)],
              ...(homogenizationContract
                ? [['Contrato da homogeneização', homogenizationContract] as const]
                : []),
              ['Motor', result.engine_version],
              ['Entrada', result.input_hash],
              ['Avaliando', result.subject_property_id],
              ['Classificação', 'Prévia de saneamento'],
              ['Qualificação científica', QUALIFICATION_NOT_ESTABLISHED],
              [
                'Elegibilidade',
                eligibilityText([
                  ['Prévia', result.eligibility.preview],
                  ['Atos', result.eligibility.acts],
                  ['Precisão', result.eligibility.precision],
                  ['Adoção', result.eligibility.adoption],
                ]),
              ],
              ['Unidades dos atributos', unitsText(units)],
              ['Atributos textuais', textKeysText(result.text_keys)],
              ['Estado inicial', preview.initialStateHash],
              ['Estado final', preview.finalStateHash],
              [
                'Preparação congelada',
                samePreparation
                  ? `Idêntica à da homogeneização abaixo · amostra ${result.preparation.canonicalSampleHash}`
                  : `Própria desta prévia, abaixo · amostra ${result.preparation.canonicalSampleHash}`,
              ],
            ]}
          />
          <div className="runtime-table-wrap">
            <table>
              <caption>Estados encadeados das rodadas</caption>
              <thead>
                <tr>
                  <th scope="col">Rodada</th>
                  <th scope="col">Estado de entrada</th>
                  <th scope="col">Estado de saída</th>
                </tr>
              </thead>
              <tbody>
                {preview.rounds.map(round => (
                  <tr key={round.index}>
                    <th scope="row">{round.index}</th>
                    <td>{round.inputStateHash}</td>
                    <td>{round.outputStateHash}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {!samePreparation && (
            <FactorPreparationMemory preparation={result.preparation} units={units} />
          )}
        </details>
      </section>
      <FactorHomogenizationEvidence result={result.homogenizationEvidence} />
    </>
  );
}
