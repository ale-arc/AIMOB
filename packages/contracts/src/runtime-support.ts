import { Option, Schema } from 'effect';
import type { RegressionMethodResult } from './method-results.js';

/**
 * Suporte multivariado do avaliando (#676), publicado pelo motor dentro da projeção da execução
 * congelada. Evidência complementar: cada bloco tem estado e motivo próprios; nenhum altera
 * amostra, modelo, valor adotado, grau ou o enquadramento normativo de extrapolação.
 */
const nullableFinite = Schema.NullOr(Schema.Finite);
const ids = Schema.Array(Schema.String);
const numbers = Schema.Record(Schema.String, Schema.Finite);
const blockStatus = Schema.Literals(['computed', 'not_applicable', 'unavailable']);
const reasonFields = {
  status: blockStatus,
  reason: Schema.optional(Schema.String),
  reason_code: Schema.optional(Schema.String),
};
const explained = Schema.makeFilter((block: { status: string; reason?: string | undefined }) =>
  block.status === 'computed' || block.reason?.trim() ? undefined : 'Bloco sem estado explicado.',
);
const scopeFields = {
  dimensions: Schema.optional(ids),
  omitted_dimensions: Schema.optional(Schema.Array(Schema.Struct({ variable: Schema.String, reason: Schema.String }))),
  population: Schema.optional(Schema.String),
  element_count: Schema.optional(Schema.Natural),
};

export const supportRangeSchema = Schema.Struct({
  variable: Schema.String,
  role: Schema.Literals(['qualitative', 'metric', 'excluded']),
  transformation: Schema.String,
  original: Schema.Struct({ minimum: Schema.Finite, maximum: Schema.Finite, subject: Schema.Finite }),
  transformed: Schema.Struct({ minimum: Schema.Finite, maximum: Schema.Finite, subject: nullableFinite }),
  inside: Schema.Boolean,
  unavailable_reason: Schema.NullOr(Schema.String),
});

const stateSchema = Schema.Struct({
  value: Schema.Finite,
  meaning: Schema.NullOr(Schema.String),
  declared: Schema.Boolean,
  count: Schema.Natural,
  element_ids: ids,
});

export const supportCoverageVariableSchema = Schema.Struct({
  variable: Schema.String,
  origin: Schema.Unknown,
  semantics_status: Schema.Literals(['declared', 'scale_missing', 'contradictory_scale']),
  subject_state: Schema.Struct({
    value: Schema.Finite,
    meaning: Schema.NullOr(Schema.String),
    count: Schema.Natural,
    status: Schema.Literals(['observed', 'not_observed', 'outside_declared_domain', 'semantics_unavailable']),
  }),
  states: Schema.Array(stateSchema),
  undeclared_sample_values: Schema.Array(Schema.Finite),
});

const combinationSchema = Schema.Struct({
  variables: ids,
  required: numbers,
  count: Schema.Natural,
  element_ids: ids,
  status: Schema.Literals(['observed', 'not_observed', 'outside_declared_domain', 'semantics_unavailable']),
});

const coverageSchema = Schema.Struct({
  ...reasonFields,
  variables: Schema.Array(supportCoverageVariableSchema),
  combination: Schema.NullOr(combinationSchema),
  observed_combinations: Schema.Array(Schema.Struct({ states: numbers, count: Schema.Natural, element_ids: ids })),
}).check(explained);

const leverageSchema = Schema.Struct({
  ...reasonFields,
  value: nullableFinite,
  quantity: Schema.Literal('new_point_leverage'),
  formula: Schema.String,
  distinct_from: Schema.String,
  observation_count: Schema.Natural,
  parameter_count: Schema.Natural,
  rank: Schema.Natural,
  multiplier: Schema.Finite,
  comparison: Schema.String,
  reference_formula: Schema.String,
  exceeds_one: Schema.optional(Schema.Boolean),
  mean_leverage: Schema.optional(Schema.Finite),
  ratio_to_mean: Schema.optional(Schema.Finite),
  reference: Schema.optional(Schema.Finite),
  above_reference: Schema.optional(Schema.Boolean),
  reading: Schema.optional(Schema.String),
}).check(explained);

const neighborsSchema = Schema.Struct({
  ...reasonFields,
  ...scopeFields,
  requested: Schema.optional(Schema.Natural),
  available: Schema.optional(Schema.Natural),
  unit: Schema.optional(Schema.String),
  note: Schema.optional(Schema.String),
  items: Schema.optional(
    Schema.Array(Schema.Struct({ element_id: Schema.String, distance: Schema.Finite, original: numbers, transformed: numbers })),
  ),
}).check(explained);

const hullSchema = Schema.Struct({
  ...reasonFields,
  ...scopeFields,
  // Ausente em execução sob o contrato 1.0.0, que só tinha facetas.
  method: Schema.optional(Schema.Literals(['facets', 'linear_programming'])),
  // As facetas distinguem a fronteira; a programação linear a inclui em `inside`.
  membership: Schema.optional(Schema.Literals(['interior', 'boundary', 'exterior', 'inside', 'outside'])),
  margin: Schema.optional(nullableFinite),
  margin_reason_code: Schema.optional(Schema.String),
  margin_reason: Schema.optional(Schema.String),
  margin_unit: Schema.optional(Schema.String),
  tolerance: Schema.optional(Schema.Finite),
  distinct_point_count: Schema.optional(Schema.Natural),
  duplicate_count: Schema.optional(Schema.Natural),
  partial_scope: Schema.optional(Schema.Boolean),
  scope_note: Schema.optional(Schema.String),
  reading: Schema.optional(Schema.String),
  plot: Schema.optional(
    Schema.NullOr(
      Schema.Struct({
        points: Schema.Array(Schema.Struct({ element_id: Schema.String, coordinates: Schema.Array(Schema.Finite) })),
        subject: Schema.Array(Schema.Finite),
        facets: Schema.Array(ids),
      }),
    ),
  ),
})
  .check(explained)
  .check(
    Schema.makeFilter(hull => {
      if (hull.status !== 'computed') return undefined;
      const programmed = hull.method === 'linear_programming';
      if (hull.membership == null || programmed !== (hull.membership === 'inside' || hull.membership === 'outside'))
        return 'Envoltório calculado sem a pertença do seu método.';
      if (!programmed) return hull.margin == null ? 'Envoltório por facetas sem margem.' : undefined;
      if (hull.margin != null) return 'Envoltório por programação linear com margem, que ela não calcula.';
      return hull.margin_reason?.trim() ? undefined : 'Margem indisponível sem motivo.';
    }),
  );

const standardizationSchema = Schema.Struct({
  ...reasonFields,
  ...scopeFields,
  parameters: Schema.optional(
    Schema.Array(Schema.Struct({ variable: Schema.String, transformation: Schema.String, mean: Schema.Finite, standard_deviation: Schema.Finite })),
  ),
  subject: Schema.optional(numbers),
}).check(explained);

export const subjectSupportSchema = Schema.Struct({
  scope: Schema.String,
  subject_property_id: Schema.NullOr(Schema.String),
  engine_version: Schema.String,
  support_hash: Schema.String,
  contract: Schema.Struct({ contract_id: Schema.String, contract_version: Schema.String, contract_hash: Schema.String }),
  policy: Schema.Struct({
    policy_id: Schema.String,
    policy_version: Schema.String,
    policy_hash: Schema.String,
    extends: Schema.String,
    source_id: Schema.String,
    provenance: Schema.NullOr(Schema.String),
    application: Schema.String,
  }),
  ranges: Schema.Struct({ status: blockStatus, element_count: Schema.Natural, variables: Schema.Array(supportRangeSchema) }),
  coverage: coverageSchema,
  leverage: leverageSchema,
  stratum: Schema.Struct({
    kind: Schema.Literals(['active_sample', 'exact_qualitative_tuple']),
    variables: ids,
    states: Schema.Record(Schema.String, nullableFinite),
    element_count: Schema.Natural,
    element_ids: ids,
  }),
  standardization: standardizationSchema,
  neighbors: neighborsSchema,
  hull: hullSchema,
});
export type SubjectSupport = typeof subjectSupportSchema.Type;
export type SupportBlockKey = 'ranges' | 'coverage' | 'leverage' | 'neighbors' | 'hull';

/** Anotação profissional ancorada no bloco, na execução, no avaliando e no hash do suporte. */
export const supportNoteSchema = Schema.Struct({
  subjectId: Schema.String.check(Schema.isUUID()),
  block: Schema.Literals(['ranges', 'coverage', 'leverage', 'neighbors', 'hull']),
  note: Schema.String,
  executionId: Schema.String.check(Schema.isUUID()),
  resultHash: Schema.String,
  supportHash: Schema.String,
});
export type SupportNote = typeof supportNoteSchema.Type;

export type SupportReading =
  | { kind: 'available'; support: SubjectSupport }
  | { kind: 'absent' }
  | { kind: 'unavailable'; reason: string };

/**
 * Suporte do avaliando na execução. Execução histórica sem o bloco preserva a ausência; bloco
 * global indisponível traz o motivo; forma inesperada nunca vira suporte demonstrado.
 */
export function subjectSupport(result: RegressionMethodResult, subjectId: string): SupportReading {
  const projection = (result.projections ?? []).find(item => item.subject_property_id === subjectId);
  const raw = projection?.['support'];
  if (raw == null) return { kind: 'absent' };
  const decoded = Option.getOrUndefined(Schema.decodeUnknownOption(subjectSupportSchema)(raw));
  if (decoded) return { kind: 'available', support: decoded };
  const reason =
    typeof raw === 'object' && !Array.isArray(raw) && typeof (raw as { reason?: unknown }).reason === 'string'
      ? String((raw as { reason: string }).reason)
      : 'Bloco de suporte em formato não reconhecido; nenhuma evidência é exibida.';
  return { kind: 'unavailable', reason };
}
