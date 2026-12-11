import type { RuntimeDocument } from '@aimob/contracts';
import { withText, withValue } from '../../document';

type ValueRecord = { values: Record<string, number>; textValues?: Record<string, string> };

/** Campo de um elemento ou avaliando: texto vai para `textValues`, número para `values`. */
export function RecordInput<T extends ValueRecord>({
  record,
  variable,
  disabled,
  label,
  onChange,
}: {
  record: T;
  variable: RuntimeDocument['dependent'];
  disabled: boolean;
  label: string;
  onChange: (next: T) => void;
}) {
  if (variable.representation === 'text')
    return (
      <input
        aria-label={label}
        disabled={disabled}
        value={record.textValues?.[variable.key] ?? ''}
        onChange={e => {
          const textValues = withText(record.textValues, variable.key, e.target.value);
          const next: Record<string, unknown> = { ...record, textValues };
          if (Object.keys(textValues).length === 0) delete next.textValues;
          onChange(next as T);
        }}
      />
    );
  return (
    <input
      aria-label={label}
      disabled={disabled}
      type="number"
      step="any"
      value={record.values[variable.key] ?? ''}
      onChange={e => onChange({ ...record, values: withValue(record.values, variable.key, e.target.value) })}
    />
  );
}
