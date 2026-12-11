import { useQuery } from '@tanstack/react-query';
import {
  object,
  type AdoptionBasis,
  type AimobClient,
  type DecimalInterval,
  type DecisionRecord,
} from './api';
import { formatNumeric } from './numeric-format';
import { readAgainstBasis, type Adoption, type Placement, type ValueReading } from './adoption';
import { toPtBrInput } from './decimal';

const money = (canonical: string) =>
  Number(canonical).toLocaleString('pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: 2 });

const percent = (value: number) =>
  `${value > 0 ? '+' : ''}${formatNumeric(value, 2)}%`;

const previousResult = 'indisponível neste resultado, anterior a esta informação';

function IntervalRow({
  label,
  interval,
  reason,
  unit,
}: {
  label: string;
  interval: DecimalInterval | null;
  reason: string | undefined;
  unit: string;
}) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>
        {interval
          ? `${money(interval.low)} a ${money(interval.high)} ${unit}`
          : `Indisponível: ${reason ?? previousResult}`}
      </dd>
    </div>
  );
}

/** Estimativa, IC, IP, campo de arbítrio e intervalo admissível, com rótulos que não se confundem. */
export function AdoptionBasisView({ basis }: { basis: AdoptionBasis }) {
  const reasons = basis.unavailableReasons;
  const limit = basis.maximumDeviationPercent;
  return (
    <dl className="runtime-adoption-basis" aria-label="Base para adoção">
      <div>
        <dt>Estimativa de tendência central</dt>
        <dd>
          {money(basis.pointEstimate)} {basis.unit}{' '}
          <small>(exata: {basis.pointEstimate.replace('.', ',')})</small>
        </dd>
      </div>
      <IntervalRow
        label="IC — intervalo de confiança da estimativa"
        interval={basis.confidenceInterval}
        reason={reasons.confidence_interval}
        unit={basis.unit}
      />
      <IntervalRow
        label="IP — intervalo de predição"
        interval={basis.predictionInterval}
        reason={reasons.prediction_interval}
        unit={basis.unit}
      />
      <IntervalRow
        label={`Campo de arbítrio${limit == null ? '' : ` (±${limit.toLocaleString('pt-BR')}%)`}`}
        interval={basis.arbitrationInterval}
        reason={reasons.arbitration_interval}
        unit={basis.unit}
      />
      <IntervalRow
        label="Intervalo admissível — valor de mercado (IC ∩ campo)"
        interval={basis.admissibleValueInterval.marketValue}
        reason={reasons.market_value}
        unit={basis.unit}
      />
      <IntervalRow
        label="Intervalo admissível — preço (IP ∩ campo)"
        interval={basis.admissibleValueInterval.price}
        reason={reasons.price}
        unit={basis.unit}
      />
    </dl>
  );
}

const placementText = (place: Placement, inside: string, outside: string) =>
  place === null ? null : place === 'inside' ? inside : outside;

/** Onde o valor cai: igual à estimativa ou desvio, campo de arbítrio e intervalo admissível. */
export function ValuePosition({ reading }: { reading: ValueReading }) {
  if (reading.kind === 'empty') return <p>Informe o valor adotado.</p>;
  if (reading.kind === 'invalid') {
    return (
      <p role="alert" className="runtime-error">
        {reading.message}
      </p>
    );
  }
  const notes = [
    reading.equalsEstimate
      ? 'Igual à estimativa'
      : `Desvio de ${percent(reading.deviationPercent)} em relação à estimativa`,
    placementText(reading.arbitration, 'dentro do campo de arbítrio', 'fora do campo de arbítrio'),
    placementText(
      reading.marketValue,
      'dentro do intervalo admissível (valor de mercado)',
      'fora do intervalo admissível (valor de mercado)',
    ),
    placementText(
      reading.price,
      'dentro do intervalo admissível (preço)',
      'fora do intervalo admissível (preço)',
    ),
  ].filter(Boolean);
  return <p aria-label="Posição do valor adotado">{notes.join(' · ')}</p>;
}

/** Passo de adoção: mostra a base, pré-preenche a estimativa e avisa antes do envio. */
export function AdoptionPanel({
  adoption,
  unit,
  gradeIII,
  disabled,
}: {
  adoption: Adoption;
  unit: string;
  gradeIII: boolean;
  disabled: boolean;
}) {
  const { basis, basisQuery, reading } = adoption;
  const differs = reading?.kind === 'read' && !reading.equalsEstimate;
  return (
    <div className="runtime-adoption">
      {basisQuery.isFetching && !basis && <p>Lendo a base para adoção…</p>}
      {basisQuery.error && (
        <p role="alert" className="runtime-error">
          {basisQuery.error.message}
        </p>
      )}
      {basis && <AdoptionBasisView basis={basis} />}
      <label>
        Valor adotado ({unit})
        <input
          value={adoption.text}
          disabled={disabled}
          onChange={event => adoption.edit(event.target.value)}
          placeholder="Ex.: 6.500,00"
        />
      </label>
      {reading && <ValuePosition reading={reading} />}
      {adoption.staleEdit && (
        <p role="status" className="runtime-notice">
          O valor foi editado antes da troca de execução ou avaliando e não foi substituído pela
          estimativa desta base. Confira-o ou restaure a estimativa.
        </p>
      )}
      {gradeIII && differs && (
        <p role="alert" className="runtime-error">
          Com enquadramento em Grau III, o núcleo só aceita a estimativa de tendência central
          (NBR 14653-2, 9.2.1.1); este valor será recusado.
        </p>
      )}
      {basis && (differs || adoption.staleEdit) && (
        <button type="button" disabled={disabled} onClick={adoption.restore}>
          Restaurar estimativa
        </button>
      )}
      {adoption.outsideField && (
        <label>
          Insuficiência do campo de arbítrio (8.2.1.5.3)
          <textarea
            value={adoption.insufficiency}
            disabled={disabled}
            onChange={event => adoption.setInsufficiency(event.target.value)}
          />
          <small>
            Valor fora do campo só é selado com a insuficiência consignada e justificada; o grau
            mínimo não é atingido e o enquadramento vinculado deve ser sem grau.
          </small>
        </label>
      )}
    </div>
  );
}

const interval = (value: DecimalInterval | null | undefined, reason: string | undefined) =>
  value ? `${money(value.low)} a ${money(value.high)}` : `indisponível${reason ? `: ${reason}` : ''}`;

/** Uma decisão registrada: valor adotado ao lado da estimativa, do campo e da justificativa. */
export function DecisionSummary({
  client,
  appraisalId,
  decision,
}: {
  client: AimobClient;
  appraisalId: string;
  decision: DecisionRecord;
}) {
  const document = decision.document;
  const executionId = String(document.executionId ?? decision.executionId ?? '');
  const subjectId = String(document.subjectId ?? decision.subjectId ?? '');
  const basis = useQuery({
    queryKey: ['adoption-basis', appraisalId, executionId, subjectId],
    queryFn: () => client.adoptionBasis(appraisalId, executionId, subjectId),
    enabled: Boolean(executionId && subjectId),
    retry: false,
  });
  const value = String(document.value ?? '');
  const unit = String(document.unit ?? '');
  const insufficiency = object(object(document.arbitration).insufficiency).justification;
  const reading = basis.data ? readAgainstBasis(toPtBrInput(value), basis.data) : null;
  return (
    <tr>
      <td>{String(object(document.subject).designation ?? subjectId)}</td>
      <td>
        {money(value)} {unit}
      </td>
      <td>
        {basis.data ? (
          <>
            {money(basis.data.pointEstimate)}
            {reading?.kind === 'read' && (
              <small>
                {' '}
                ({reading.equalsEstimate ? 'igual' : percent(reading.deviationPercent)})
              </small>
            )}
          </>
        ) : (
          (basis.error?.message ?? 'Lendo…')
        )}
      </td>
      <td>
        {basis.data &&
          interval(basis.data.arbitrationInterval, basis.data.unavailableReasons.arbitration_interval)}
        {typeof insufficiency === 'string' && (
          <small> · insuficiência consignada (8.2.1.5.3): {insufficiency}</small>
        )}
      </td>
      <td>{String(document.justification ?? '')}</td>
    </tr>
  );
}
