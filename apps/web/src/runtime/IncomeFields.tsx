/** Campos comuns às premissas das famílias de renda: fonte, decimal exato e taxa tipada. */
import {
  exactDecimalPattern,
  type IncomeCapitalization,
  type IncomeSchedule,
  type IncomeSource,
  type RuntimeDocument,
} from '@aimob/contracts';
import { periodLabels } from './income-schedule';

type DiscountRate = NonNullable<IncomeSchedule['discountRate']>;
type CapitalizationRate = IncomeCapitalization['capitalizationRate'];
export type Evidence = NonNullable<RuntimeDocument['evidence']>[number];

export function TextField({
  label,
  value,
  multiline,
  onChange,
}: {
  label: string;
  value: string;
  multiline?: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label>
      {label}
      {multiline ? (
        <textarea value={value} onChange={event => onChange(event.target.value)} />
      ) : (
        <input value={value} onChange={event => onChange(event.target.value)} />
      )}
    </label>
  );
}

export function SourceFields({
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

export function DecimalField({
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

export function RateFields<Rate extends DiscountRate | CapitalizationRate>({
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
