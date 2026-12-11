import { isRecord, type Json } from './json-read';
import { formatNumeric } from './numeric-format';

/** Labels and texts shared by the factor panels (preparation, homogenization, preview). */

export const referenceLabel = {
  appraised_property: 'Imóvel avaliando real',
  paradigm_situation: 'Situação paradigma declarada no dossiê',
} as const;

export const natureLabel: Record<string, string> = {
  offer: 'Oferta',
  transaction: 'Transação',
  assessment: 'Avaliação (não admitida como dado ativo)',
  other: 'Outra (não admitida como dado ativo)',
};

export const MISSING_IN_SAMPLE = 'Não registrado na amostra auditada';

export const contractText = (contract: { version: string; sha256: string }) =>
  `${contract.version} · ${contract.sha256}`;

/** Eligibility flags of a factors result; the contracts only admit `false`. */
export const eligibilityText = (flags: readonly (readonly [string, boolean])[]) =>
  flags.map(([label, value]) => `${label}: ${value ? 'sim' : 'não'}`).join(' · ');

export const QUALIFICATION_NOT_ESTABLISHED = 'Não estabelecida';

/** `attribute_units` of a result (open field on the preview): `key: unit; …`. */
export function unitsOf(value: Json): Record<string, string> {
  if (!isRecord(value)) return {};
  return Object.fromEntries(
    Object.entries(value).flatMap(([key, unit]) => (typeof unit === 'string' ? [[key, unit]] : [])),
  );
}

export function unitsText(units: Record<string, string>): string {
  return (
    Object.entries(units)
      .map(([key, unit]) => `${key}: ${unit}`)
      .join('; ') || 'Nenhuma unidade declarada'
  );
}

export function textKeysText(value: Json): string {
  const keys = Array.isArray(value) ? value.filter(key => typeof key === 'string') : [];
  return keys.join(', ') || 'Nenhum atributo textual';
}

/** Numeric `values` (with their unit) and `texts` frozen with a sample element or reference. */
export function attributesText(holder: Json, units: Record<string, string>): string {
  const read = (key: string) => {
    const entries = isRecord(holder) ? holder[key] : undefined;
    return isRecord(entries) ? Object.entries(entries) : [];
  };
  const parts = [
    ...read('values').map(([key, value]) =>
      typeof value === 'number'
        ? `${key} ${formatNumeric(value)}${units[key] ? ` ${units[key]}` : ''}`
        : `${key} ${String(value)}`,
    ),
    ...read('texts').map(([key, value]) => `${key} ${String(value)}`),
  ];
  return parts.join('; ') || 'Nenhum atributo registrado';
}
