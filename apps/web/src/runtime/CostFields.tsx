/** Campos comuns da composição do custo: declaração, preço, parcela e mapa de cobertura. */
import type {
  CostCoverageItem,
  CostDeclaration,
  CostPrice,
  CostTerm,
} from '@aimob/contracts';
import { DecimalField, type Evidence } from './IncomeFields';
import { coverageKeyLabels, declarationStateLabels, treatmentLabels } from './cost-composition';

function EvidenceChoices({
  cited,
  evidence,
  onChange,
}: {
  cited: readonly string[];
  evidence: readonly Evidence[];
  onChange: (ids: string[]) => void;
}) {
  return (
    <>
      {evidence.map(item => (
        <label key={item.id}>
          <input
            type="checkbox"
            checked={cited.includes(item.id)}
            onChange={event =>
              onChange(
                event.target.checked ? [...cited, item.id] : cited.filter(id => id !== item.id),
              )
            }
          />
          {item.originalName}
        </label>
      ))}
    </>
  );
}

/** Pendente, não aplicável e declarada são estados distintos; nenhum vira zero. */
export function DeclarationFields({
  legend,
  value,
  evidence,
  onChange,
}: {
  legend: string;
  value: CostDeclaration;
  evidence: readonly Evidence[];
  onChange: (value: CostDeclaration) => void;
}) {
  return (
    <fieldset aria-label={legend}>
      <legend>{legend}</legend>
      <label>
        Situação
        <select
          value={value.state}
          onChange={event =>
            onChange({ ...value, state: event.target.value as CostDeclaration['state'] })
          }
        >
          {Object.entries(declarationStateLabels).map(([state, label]) => (
            <option key={state} value={state}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Declaração e fundamento
        <textarea
          value={value.statement}
          onChange={event => onChange({ ...value, statement: event.target.value })}
        />
      </label>
      <EvidenceChoices
        cited={value.evidenceIds ?? []}
        evidence={evidence}
        onChange={ids => {
          const { evidenceIds: _, ...rest } = value;
          onChange(ids.length ? { ...rest, evidenceIds: ids } : rest);
        }}
      />
    </fieldset>
  );
}

/** Preço declarado ou pendente com motivo; ausência nunca é zero. */
export function PriceField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: CostPrice;
  onChange: (value: CostPrice) => void;
}) {
  return (
    <div className="runtime-form-grid" role="group" aria-label={label}>
      <label>
        {label}
        <select
          value={value.state}
          onChange={event =>
            onChange(
              event.target.value === 'declared'
                ? { state: 'declared', value: '0' }
                : { state: 'pending', reason: 'Valor ainda não informado.' },
            )
          }
        >
          <option value="declared">Declarado</option>
          <option value="pending">Pendente</option>
        </select>
      </label>
      {value.state === 'declared' ? (
        <DecimalField label="Valor" value={value.value} onChange={next => onChange({ ...value, value: next })} />
      ) : (
        <label>
          Motivo da pendência
          <input value={value.reason} onChange={event => onChange({ ...value, reason: event.target.value })} />
        </label>
      )}
    </div>
  );
}

/** Parcela ou taxa: declarada com valor, não aplicável ou pendente. */
export function TermFields({
  legend,
  value,
  onChange,
}: {
  legend: string;
  value: CostTerm;
  onChange: (value: CostTerm) => void;
}) {
  return (
    <fieldset aria-label={legend}>
      <legend>
        {legend} — cobertura {coverageKeyLabels[value.coverageKey] ?? value.coverageKey}
      </legend>
      <label>
        Situação
        <select
          value={value.state}
          onChange={event => {
            const { value: _, ...rest } = value;
            const state = event.target.value as CostTerm['state'];
            onChange(state === 'declared' ? { ...rest, state, value: '0' } : { ...rest, state });
          }}
        >
          {Object.entries(declarationStateLabels).map(([state, label]) => (
            <option key={state} value={state}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {value.state === 'declared' && (
        <DecimalField
          label="Valor"
          value={value.value ?? '0'}
          onChange={next => onChange({ ...value, value: next })}
        />
      )}
      <label>
        Fundamento
        <input value={value.statement} onChange={event => onChange({ ...value, statement: event.target.value })} />
      </label>
    </fieldset>
  );
}

/** Mapa de cobertura e incidência: cada parcela entra exatamente uma vez. */
export function CoverageMapFields({
  items,
  onChange,
}: {
  items: readonly CostCoverageItem[];
  onChange: (items: CostCoverageItem[]) => void;
}) {
  const replace = (index: number, next: CostCoverageItem) =>
    onChange(items.map((item, at) => (at === index ? next : item)));
  return (
    <fieldset aria-label="Mapa de cobertura">
      <legend>Mapa de cobertura e incidência</legend>
      {items.map((item, index) => (
        <div className="runtime-form-grid" key={index}>
          <label>
            Parcela
            <input value={item.key} onChange={event => replace(index, { ...item, key: event.target.value })} />
          </label>
          <label>
            Tratamento
            <select
              value={item.treatment}
              onChange={event =>
                replace(index, { ...item, treatment: event.target.value as CostCoverageItem['treatment'] })
              }
            >
              {Object.entries(treatmentLabels).map(([treatment, label]) => (
                <option key={treatment} value={treatment}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <label>
            Fundamento
            <input value={item.statement} onChange={event => replace(index, { ...item, statement: event.target.value })} />
          </label>
          <button type="button" onClick={() => onChange(items.filter((_, at) => at !== index))}>
            Retirar item
          </button>
        </div>
      ))}
      <button
        type="button"
        onClick={() =>
          onChange([...items, { key: '', treatment: 'pending', statement: 'Cobertura a examinar.' }])
        }
      >
        Acrescentar item de cobertura
      </button>
    </fieldset>
  );
}
