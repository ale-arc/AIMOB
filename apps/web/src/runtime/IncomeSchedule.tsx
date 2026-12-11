import { useQuery } from '@tanstack/react-query';
import {
  exactDecimalPattern,
  type IncomeSchedule,
  type IncomeScheduleProjection,
  type IncomeSource,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';

type Regime = IncomeSchedule['monetaryBasis']['regime'];
type DiscountRate = NonNullable<IncomeSchedule['discountRate']>;
type CapitalizationRate = NonNullable<IncomeSchedule['capitalizationRate']>;
type Evidence = NonNullable<RuntimeDocument['evidence']>[number];

const regimeLabels: Record<Regime, string> = { real: 'Real', nominal: 'Nominal' };
const periodLabels = { monthly: 'Mensal', annual: 'Anual' } as const;

/** Decimal exato em texto para a leitura em pt-BR, sem passar por ponto flutuante. */
export function formatExact(text: string): string {
  const negative = text.startsWith('-');
  const [whole = '0', fraction] = (negative ? text.slice(1) : text).split('.');
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
  return `${negative ? '-' : ''}${grouped}${fraction ? `,${fraction}` : ''}`;
}

const pending = (statement: string): IncomeSource => ({ state: 'pending', statement });
const nonpositive = (value: string) => /^-/.test(value) || /^0(\.0+)?$/.test(value);

/** Premissas iniciais: tudo pendente, na data-base do caso, sem taxa declarada. */
export function newIncomeSchedule(baseDate: string): IncomeSchedule {
  return {
    monetaryBasis: { currency: 'BRL', baseDate, regime: 'real' },
    horizonMonths: 12,
    initialFlow: '0',
    monthlyFlows: Array.from({ length: 12 }, () => '0'),
    flowsSource: pending('Fluxos ainda sem fonte declarada.'),
  };
}

function SourceFields({
  legend,
  source,
  evidence,
  onChange,
}: {
  legend: string;
  source: IncomeSource;
  evidence: readonly Evidence[];
  onChange: (source: IncomeSource) => void;
}) {
  const cited = source.evidenceIds ?? [];
  return (
    <fieldset aria-label={legend}>
      <legend>{legend}</legend>
      <label>
        Situação
        <select
          value={source.state}
          onChange={event =>
            onChange({ ...source, state: event.target.value as IncomeSource['state'] })
          }
        >
          <option value="declared">Declarada</option>
          <option value="pending">Pendente</option>
        </select>
      </label>
      <label>
        Fonte e justificativa
        <textarea
          value={source.statement}
          onChange={event => onChange({ ...source, statement: event.target.value })}
        />
      </label>
      <label>
        Data de apuração
        <input
          type="date"
          value={source.ascertainedAt ?? ''}
          onChange={event => {
            const { ascertainedAt: _, ...rest } = source;
            onChange(event.target.value ? { ...rest, ascertainedAt: event.target.value } : rest);
          }}
        />
      </label>
      {evidence.map(item => (
        <label key={item.id}>
          <input
            type="checkbox"
            checked={cited.includes(item.id)}
            onChange={event => {
              const next = event.target.checked
                ? [...cited, item.id]
                : cited.filter(id => id !== item.id);
              const { evidenceIds: _, ...rest } = source;
              onChange(next.length ? { ...rest, evidenceIds: next } : rest);
            }}
          />
          {item.originalName}
        </label>
      ))}
    </fieldset>
  );
}

function DecimalField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const valid = exactDecimalPattern.test(value);
  return (
    <label>
      {label}
      <input
        inputMode="decimal"
        value={value}
        aria-invalid={!valid}
        onChange={event => onChange(event.target.value.trim())}
      />
      {!valid && <small>Use decimal com ponto, sem milhar nem expoente (ex.: 1500.25).</small>}
    </label>
  );
}

function RateFields<Rate extends DiscountRate | CapitalizationRate>({
  legend,
  rate,
  evidence,
  onChange,
}: {
  legend: string;
  rate: Rate;
  evidence: readonly Evidence[];
  onChange: (rate: Rate) => void;
}) {
  return (
    <fieldset aria-label={legend}>
      <legend>{legend}</legend>
      <DecimalField
        label="Taxa efetiva (fração; 0.01 = 1%)"
        value={rate.value}
        onChange={value => onChange({ ...rate, value })}
      />
      <label>
        Período
        <select
          value={rate.period}
          onChange={event =>
            onChange({ ...rate, period: event.target.value as Rate['period'] })
          }
        >
          <option value="monthly">{periodLabels.monthly}</option>
          <option value="annual">{periodLabels.annual}</option>
        </select>
      </label>
      <SourceFields
        legend={`Fonte da ${legend.toLowerCase()}`}
        source={rate.source}
        evidence={evidence}
        onChange={source => onChange({ ...rate, source })}
      />
    </fieldset>
  );
}

type EditorProps = {
  value: IncomeSchedule | undefined;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (value: IncomeSchedule) => void;
  onRemove: () => void;
};

/**
 * Premissas monetárias e cronograma de renda (R1). Valores e taxas ficam em texto decimal exato;
 * o núcleo confere tudo ao confirmar a revisão. A taxa de desconto e a de capitalização são
 * premissas distintas, sempre na mesma base real/nominal dos valores.
 */
export function IncomeScheduleEditor({ value, document, disabled, onChange, onRemove }: EditorProps) {
  const [flowsText, setFlowsText] = useState((value?.monthlyFlows ?? []).join('\n'));
  const evidence = document.evidence ?? [];
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Premissas de renda">
        <legend>Premissas de renda e cronograma</legend>
        <p>Declare moeda, data-base, regime, fluxos e taxas para os métodos de renda.</p>
        <button
          type="button"
          onClick={() => {
            const next = newIncomeSchedule(document.baseDate);
            setFlowsText(next.monthlyFlows.join('\n'));
            onChange(next);
          }}
        >
          Declarar premissas de renda
        </button>
      </fieldset>
    );
  }
  const update = (patch: Partial<IncomeSchedule>) =>
    onChange({
      ...value,
      ...patch,
      monetaryBasis: { ...value.monetaryBasis, ...patch.monetaryBasis, baseDate: document.baseDate },
    });
  const setRegime = (regime: Regime) => {
    const { discountRate, capitalizationRate } = value;
    onChange({
      ...value,
      monetaryBasis: { ...value.monetaryBasis, regime, baseDate: document.baseDate },
      ...(discountRate ? { discountRate: { ...discountRate, regime } } : {}),
      ...(capitalizationRate ? { capitalizationRate: { ...capitalizationRate, regime } } : {}),
    });
  };
  const discount = value.discountRate;
  const capitalization = value.capitalizationRate;
  const flowCount = flowsText.split('\n').filter(line => line.trim()).length;
  return (
    <fieldset disabled={disabled} aria-label="Premissas de renda">
      <legend>Premissas de renda e cronograma</legend>
      <p>
        Moeda: BRL. Data-base: {value.monetaryBasis.baseDate}
        {value.monetaryBasis.baseDate !== document.baseDate &&
          ` (o caso está em ${document.baseDate}; qualquer alteração adota a data-base do caso)`}
        .
      </p>
      <label>
        Regime dos valores e das taxas
        <select value={value.monetaryBasis.regime} onChange={e => setRegime(e.target.value as Regime)}>
          <option value="real">{regimeLabels.real}</option>
          <option value="nominal">{regimeLabels.nominal}</option>
        </select>
      </label>
      <label>
        Horizonte (meses)
        <input
          type="number"
          min={1}
          max={1200}
          value={value.horizonMonths}
          onChange={event => update({ horizonMonths: Number(event.target.value) })}
        />
      </label>
      <DecimalField
        label="Fluxo inicial na data-base (sem desconto)"
        value={value.initialFlow}
        onChange={initialFlow => update({ initialFlow })}
      />
      <label>
        Fluxos do fim de cada mês, um por linha
        <textarea
          value={flowsText}
          onChange={event => setFlowsText(event.target.value)}
          onBlur={() =>
            update({
              monthlyFlows: flowsText
                .split('\n')
                .map(line => line.trim())
                .filter(Boolean),
            })
          }
        />
      </label>
      {flowCount !== value.horizonMonths && (
        <p role="status">
          {flowCount} fluxo(s) para {value.horizonMonths} mês(es): declare um fluxo por mês.
        </p>
      )}
      <SourceFields
        legend="Fonte dos fluxos"
        source={value.flowsSource}
        evidence={evidence}
        onChange={flowsSource => update({ flowsSource })}
      />
      <label>
        <input
          type="checkbox"
          checked={Boolean(discount)}
          onChange={event => {
            const { discountRate: _, ...rest } = value;
            onChange(
              event.target.checked
                ? {
                    ...rest,
                    discountRate: {
                      value: '0.01',
                      period: 'monthly',
                      regime: value.monetaryBasis.regime,
                      source: pending('Taxa de desconto a fundamentar.'),
                    },
                  }
                : rest,
            );
          }}
        />
        Declarar taxa de desconto
      </label>
      {discount && (
        <>
          <RateFields
            legend="Taxa de desconto"
            rate={discount}
            evidence={evidence}
            onChange={rate => {
              const { nonpositiveJustification, ...plain } = rate;
              update({
                discountRate: nonpositive(rate.value)
                  ? {
                      ...plain,
                      nonpositiveJustification:
                        nonpositiveJustification ?? pending('Fundamente a taxa não positiva.'),
                    }
                  : plain,
              });
            }}
          />
          {discount.nonpositiveJustification && (
            <SourceFields
              legend="Fundamentação da taxa de desconto não positiva"
              source={discount.nonpositiveJustification}
              evidence={evidence}
              onChange={nonpositiveJustification =>
                update({ discountRate: { ...discount, nonpositiveJustification } })
              }
            />
          )}
        </>
      )}
      <label>
        <input
          type="checkbox"
          checked={Boolean(capitalization)}
          onChange={event => {
            const { capitalizationRate: _, ...rest } = value;
            onChange(
              event.target.checked
                ? {
                    ...rest,
                    capitalizationRate: {
                      value: '0.08',
                      period: 'annual',
                      regime: value.monetaryBasis.regime,
                      source: pending('Taxa de capitalização a fundamentar.'),
                    },
                  }
                : rest,
            );
          }}
        />
        Declarar taxa de capitalização
      </label>
      {capitalization && (
        <RateFields
          legend="Taxa de capitalização"
          rate={capitalization}
          evidence={evidence}
          onChange={capitalizationRate => update({ capitalizationRate })}
        />
      )}
      <button type="button" onClick={onRemove}>
        Retirar premissas de renda
      </button>
    </fieldset>
  );
}

const rateText = (rate: IncomeScheduleProjection['rates']['discount']) =>
  rate
    ? `${formatExact(rate.value)} ${periodLabels[rate.period].toLowerCase()} (${regimeLabels[rate.regime].toLowerCase()})${rate.nonpositive ? ', não positiva com fundamentação' : ''}`
    : 'não declarada';

/** Cronograma conferido pelo núcleo: instantes, valores exatos e consolidação anual. */
export function IncomeScheduleProjectionView({ projection }: { projection: IncomeScheduleProjection }) {
  return (
    <section className="runtime-card" aria-label="Cronograma de renda">
      <h3>Cronograma de renda</h3>
      <p>
        {projection.monetaryBasis.currency}, data-base {projection.monetaryBasis.baseDate}, regime{' '}
        {regimeLabels[projection.monetaryBasis.regime].toLowerCase()}, {projection.horizonMonths}{' '}
        mês(es). Taxa de desconto: {rateText(projection.rates.discount)}. Taxa de capitalização:{' '}
        {rateText(projection.rates.capitalization)}.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Fluxos por instante</caption>
          <thead>
            <tr>
              <th>Mês</th>
              <th>Instante</th>
              <th>Expoente de desconto (meses)</th>
              <th>Valor exato</th>
              <th>Valor (2 casas)</th>
            </tr>
          </thead>
          <tbody>
            {projection.periods.map(period => (
              <tr key={period.month}>
                <th scope="row">{period.kind === 'initial' ? 'Inicial' : period.month}</th>
                <td>{period.instant}</td>
                <td>{period.discountExponentMonths}</td>
                <td>{formatExact(period.amount.exact)}</td>
                <td>{formatExact(period.amount.display2)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="runtime-table-wrap">
        <table>
          <caption>Consolidação anual para consulta</caption>
          <thead>
            <tr>
              <th>Ano</th>
              <th>Meses</th>
              <th>Soma (2 casas)</th>
            </tr>
          </thead>
          <tbody>
            {projection.years.map(year => (
              <tr key={year.year}>
                <th scope="row">{year.year}</th>
                <td>
                  {year.firstMonth} a {year.lastMonth}
                  {year.complete ? '' : ' (parcial)'}
                </td>
                <td>{formatExact(year.total.display2)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p>
        Fluxo inicial {formatExact(projection.totals.initial.display2)}; soma dos meses{' '}
        {formatExact(projection.totals.monthly.display2)}; soma sem desconto{' '}
        {formatExact(projection.totals.undiscounted.display2)} (não é valor do imóvel).
      </p>
      <p>
        Valores autoritativos exatos; as duas casas são apresentação, com meio centavo arredondado
        para longe do zero. Divisões seguirão a política {projection.precision.divisionPolicy}.
      </p>
      {projection.pendingPremises.length > 0 && (
        <p>Premissas pendentes: {projection.pendingPremises.join(', ')}.</p>
      )}
      <p>O cronograma não qualifica fontes nem caso e não habilita adoção.</p>
    </section>
  );
}

/** Consulta explícita do cronograma da revisão confirmada; nada é gravado. */
export function IncomeScheduleRead({
  client,
  appraisal,
  dirty,
}: {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  dirty: boolean;
}) {
  const [requested, setRequested] = useState(false);
  const query = useQuery({
    queryKey: ['income-schedule', appraisal.id, appraisal.revision],
    queryFn: () => client.incomeSchedule(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.incomeSchedule) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Conferir cronograma da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; a conferência usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <IncomeScheduleProjectionView projection={query.data} />}
    </>
  );
}
