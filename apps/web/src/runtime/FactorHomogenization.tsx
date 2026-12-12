import type { FactorDispersion, FactorHomogenizationResult } from '@aimob/contracts';
import { FactorPreparationMemory, IdentityTable } from './FactorFrozenMemory';
import {
  contractText,
  eligibilityText,
  QUALIFICATION_NOT_ESTABLISHED,
  textKeysText,
  unitsText,
} from './factor-labels';
import { formatNumeric } from './numeric-format';

const decimal = (value: string) => value.replace('.', ',');

function DispersionTable({
  title,
  unit,
  rows,
}: {
  title: string;
  unit: string;
  rows: readonly { label: string; dispersion: FactorDispersion }[];
}) {
  return (
    <div className="runtime-table-wrap">
      <table>
        <caption>{title}</caption>
        <thead>
          <tr>
            <th scope="col">Condição</th>
            <th scope="col">Comparáveis</th>
            <th scope="col">n</th>
            <th scope="col">Média ({unit})</th>
            <th scope="col">Variância amostral ({unit})²</th>
            <th scope="col">Desvio-padrão amostral ({unit})</th>
            <th scope="col">Coeficiente de variação (%)</th>
            <th scope="col">Estado e motivos</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ label, dispersion }) => (
            <tr key={label}>
              <th scope="row" className="runtime-row-header">{label}</th>
              <td>{dispersion.elementIds.join(', ') || 'Nenhum comparável'}</td>
              <td>{dispersion.count}</td>
              <td>{formatNumeric(dispersion.mean)}</td>
              <td>{formatNumeric(dispersion.sampleVariance)}</td>
              <td>{formatNumeric(dispersion.sampleStandardDeviation)}</td>
              <td>{formatNumeric(dispersion.coefficientOfVariationPercent)}</td>
              <td>
                {dispersion.state === 'computed' ? 'Calculada' : 'Indisponível'}
                {dispersion.reasons.map(reason => (
                  <p key={reason}>{reason}</p>
                ))}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Memory of the limited additive homogenization (F2): per-comparable parcels, effect on the same
 * set and basis, B.2.2 alerts and Table 3 item 4 intervals. Never offers adoption or an interval. */
export function FactorHomogenizationEvidence({ result }: { result: FactorHomogenizationResult }) {
  const { preparation, homogenization, analysis, exclusionEffect, normativeComponents } = result;
  const unit = preparation.priceBasis.unit;
  const intervals = normativeComponents.adjustmentIntervals;
  return (
    <section className="runtime-card">
      <h3>Homogeneização e análise de efeito</h3>
      {result.engine_version === '2.1.0' && (
        <p role="alert" className="runtime-notice">
          Resultado histórico 2.1.0: esta versão podia incluir preço zero de comparável excluído na
          dispersão original de todos os registros. Os preços e resultados publicados nesta execução
          são preservados. Para a correção, registre uma nova execução com o contrato corrente.
        </p>
      )}
      <p>
        Matemática limitada na condição da{' '}
        {preparation.reference.kind === 'appraised_property'
          ? 'referência real'
          : 'situação paradigma'}
        : {preparation.reference.designation} · {preparation.reference.id}. Avaliando:{' '}
        {preparation.subjectId}.
      </p>
      <p>{preparation.reference.justification}</p>
      <p>
        Base: {preparation.priceBasis.baseLabel} ·{' '}
        {formatNumeric(preparation.priceBasis.referenceBase)} · {preparation.priceBasis.source}
      </p>
      <p className="runtime-notice">
        Qualificação científica não estabelecida. Precisão e adoção permanecem indisponíveis; não há
        IC nesta análise.
      </p>
      {[...result.scientificQualification.reasons, ...result.eligibility.reasons].map(reason => (
        <p key={reason}>{reason}</p>
      ))}
      <p>
        {homogenization.state === 'computed'
          ? 'Homogeneização calculada.'
          : 'Homogeneização indisponível.'}
      </p>
      {homogenization.reasons.map(reason => (
        <p className="runtime-notice" key={reason}>
          {reason}
        </p>
      ))}
      {homogenization.elements.length > 0 && (
        <div className="runtime-table-wrap">
          <table>
            <caption>Memória por comparável ({unit})</caption>
            <thead>
              <tr>
                <th scope="col">Comparável</th>
                <th scope="col">Preço original</th>
                <th scope="col">Oferta individual</th>
                <th scope="col">Preço após oferta</th>
                <th scope="col">Parcelas, efeito isolado e fonte</th>
                <th scope="col">M aditivo sem oferta</th>
                <th scope="col">Multiplicador com oferta</th>
                <th scope="col">Preço homogeneizado</th>
              </tr>
            </thead>
            <tbody>
              {homogenization.elements.map(element => (
                <tr key={element.elementId}>
                  <th scope="row" className="runtime-row-header">{element.elementId}</th>
                  <td>{formatNumeric(element.observedValue)}</td>
                  <td>
                    {formatNumeric(element.offer.value)}
                    <p>{element.offer.justification}</p>
                  </td>
                  <td>{formatNumeric(element.offerAdjustedValue)}</td>
                  <td>
                    {element.factors.length
                      ? element.factors.map(factor => (
                          <section key={factor.characteristicKey}>
                            <p>
                              {factor.characteristicKey} · fator {formatNumeric(factor.value)} ·
                              parcela do neutro {decimal(factor.delta)} · contribuição após oferta{' '}
                              {formatNumeric(factor.priceContribution)} {unit} · preço isolado{' '}
                              {formatNumeric(factor.isolatedHomogenizedValue)} {unit}.
                            </p>
                            <p>
                              Fonte {factor.sourceRef.sourceId} · versão {factor.sourceRef.version}{' '}
                              · {factor.sourceRef.hash}
                            </p>
                          </section>
                        ))
                      : 'Nenhum fator de característica aplicado'}
                  </td>
                  <td>{decimal(element.additiveMultiplier)}</td>
                  <td>{formatNumeric(element.combinedMultiplier)}</td>
                  <td>{formatNumeric(element.homogenizedValue)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <h4>Efeito no conjunto ativo</h4>
      <p>
        Mesmos comparáveis: {analysis.activeIds.join(', ') || 'nenhum'}. Mesma base: {unit}. A
        oferta permanece própria de cada elemento nas comparações isoladas; característica ausente
        não recebe fator ou fonte inventados.
      </p>
      <DispersionTable
        title="Efeito no mesmo conjunto e na mesma base"
        unit={unit}
        rows={[
          { label: 'Preços originais', dispersion: analysis.original },
          { label: 'Somente oferta', dispersion: analysis.offerAdjusted },
          ...analysis.isolated.map(effect => ({
            label: `Oferta e somente ${effect.characteristicKey}`,
            dispersion: effect.dispersion,
          })),
          { label: 'Oferta e fatores', dispersion: analysis.homogenized },
        ]}
      />
      {analysis.isolated.map(effect => (
        <details key={effect.characteristicKey}>
          <summary>Preços no efeito isolado de {effect.characteristicKey}</summary>
          <ul>
            {effect.prices.map(price => (
              <li key={price.elementId}>
                {price.elementId}: {formatNumeric(price.value)} {unit} ·{' '}
                {price.applied
                  ? 'característica aplicada'
                  : 'característica não aplicada; sem declaração de fator neutro'}
              </li>
            ))}
          </ul>
        </details>
      ))}
      <p>
        Dispersão menor, sozinha, não comprova validade do estudo. Esta análise não exclui elementos
        automaticamente.
      </p>
      <h4>Estado auditado das exclusões</h4>
      <p>
        Todos os registros: {exclusionEffect.allRecordedIds.join(', ') || 'nenhum'}. Excluídos:{' '}
        {exclusionEffect.excludedIds.join(', ') || 'nenhum'}.
      </p>
      <p>{exclusionEffect.reason}</p>
      <DispersionTable
        title="Estado auditado das exclusões"
        unit={unit}
        rows={[
          { label: 'Originais de todos os registros', dispersion: exclusionEffect.originalAllRecorded },
          { label: 'Originais dos ativos', dispersion: exclusionEffect.originalActive },
        ]}
      />
      <h4>Fatores isolados — B.2.2</h4>
      <p>
        Alertas informativos por fator, sem exclusão automática. Este crivo não define o fundamento
        do conjunto.
      </p>
      {normativeComponents.b22Alerts.length === 0 ? (
        <p>Nenhum alerta de B.2.2 publicado nesta execução.</p>
      ) : (
        normativeComponents.b22Alerts.map(alert => (
          <p key={`${alert.elementId}/${alert.characteristicKey}`}>
            {alert.elementId} · {alert.characteristicKey}: {formatNumeric(alert.value)}, faixa [
            {decimal(alert.lower)}; {decimal(alert.upper)}]. {alert.reason} Fonte{' '}
            {alert.sourceRef.sourceId} · versão {alert.sourceRef.version} · {alert.sourceRef.hash}{' '}
            · {alert.referenceId}.
          </p>
        ))
      )}
      <h4>Intervalos do conjunto — Item 4 da Tabela 3</h4>
      <p>
        Comparação do M aditivo sem oferta, separada dos alertas individuais; não produz fundamento
        final.
        {intervals.smallSampleOverride
          ? ' Faixa especial para menos de cinco comparáveis ativos aplicada.'
          : ''}
      </p>
      <ul>
        {(['III', 'II', 'I'] as const).map(grade => {
          const check = intervals[grade];
          return (
            <li key={grade}>
              Faixa {grade}: [{decimal(check.lower)}; {decimal(check.upper)}] ·{' '}
              {check.state === 'unavailable'
                ? 'indisponível'
                : check.satisfied
                  ? 'atendida no recorte'
                  : 'não atendida no recorte'}
              .{check.violatingIds.length > 0 && ` Fora da faixa: ${check.violatingIds.join(', ')}.`}
              {check.reasons.map(reason => (
                <p key={reason}>{reason}</p>
              ))}
            </li>
          );
        })}
      </ul>
      <p>
        {normativeComponents.profile.label} · {normativeComponents.profile.profileVersion} ·{' '}
        {normativeComponents.profile.profileHash} · {intervals.referenceId}.
      </p>
      <details>
        <summary>Identidade e memória integral</summary>
        <IdentityTable
          caption="Identidade da homogeneização"
          rows={[
            ['Motor', result.engine_version],
            ['Contrato da homogeneização', contractText(result.homogenization_contract)],
            ['Contrato de fontes', contractText(result.sources_contract)],
            ['Entrada', result.input_hash],
            ['Avaliando', result.subject_property_id],
            ['Classificação', 'Homogeneização limitada'],
            ['Qualificação científica', QUALIFICATION_NOT_ESTABLISHED],
            [
              'Elegibilidade',
              eligibilityText([
                ['Homogeneização', result.eligibility.homogenization],
                ['Precisão', result.eligibility.precision],
                ['Adoção', result.eligibility.adoption],
              ]),
            ],
            ['Unidades dos atributos', unitsText(result.attribute_units)],
            ['Atributos textuais', textKeysText(result.text_keys)],
          ]}
        />
        <FactorPreparationMemory preparation={preparation} units={result.attribute_units} />
      </details>
    </section>
  );
}
