import { Option, Schema } from 'effect';
import { methodIntervalSchema, type RegressionMethodResult } from './method-results.js';

/** Elasticidade pontual de uma regressora: valor ou motivo da indisponibilidade, nunca 0 por falta. */
export const elasticityReadingSchema = Schema.Struct({
  value: Schema.NullOr(Schema.Finite),
  unavailable_reason: Schema.NullOr(Schema.String),
});

export const elasticityPointSchema = Schema.Struct({
  point_kind: Schema.Literals(['subject', 'sample_mean']),
  subject_property_id: Schema.NullOr(Schema.String),
  designation: Schema.NullOr(Schema.String),
  values: Schema.Record(Schema.String, Schema.Finite),
  estimate: Schema.NullOr(Schema.Finite),
  elasticities: Schema.Record(Schema.String, elasticityReadingSchema),
});

/** Seção "Comportamento do modelo" publicada pelo motor com o resultado da regressão. */
export const modelBehaviorSchema = Schema.Struct({
  estimating_function: Schema.Struct({
    dependent_scale: Schema.String,
    transformed_scale: Schema.String,
    dependent_transformation: Schema.String,
  }),
  elasticity: Schema.Struct({
    formula: Schema.String,
    convention: Schema.String,
    points: Schema.Array(elasticityPointSchema),
  }),
});

export const responseCurvePointSchema = Schema.Struct({
  value: Schema.Finite,
  estimate: Schema.Finite,
  confidence_interval: Schema.NullOr(methodIntervalSchema),
  prediction_interval: Schema.NullOr(methodIntervalSchema),
  interval_unavailable_reason: Schema.NullOr(Schema.String),
  is_subject: Schema.Boolean,
  extrapolation: Schema.Boolean,
  extrapolated_variables: Schema.Array(Schema.String),
});

/** Curva de resposta calculada sob demanda pelo núcleo; não integra o hash da execução. */
export const responseCurveSchema = Schema.Struct({
  variable: Schema.String,
  variable_label: Schema.String,
  transformation: Schema.String,
  subject_property_id: Schema.NullOr(Schema.String),
  designation: Schema.String,
  subject_value: Schema.Finite,
  confidence_level: Schema.Finite,
  discrete: Schema.Boolean,
  sample_range: Schema.Struct({ minimum: Schema.Finite, maximum: Schema.Finite }),
  points: Schema.Array(responseCurvePointSchema),
  excluded: Schema.Array(
    Schema.Struct({ value: Schema.Finite, is_subject: Schema.Boolean, reason: Schema.String }),
  ),
});

/** Veredito profissional de coerência com o mercado, ancorado na execução em que foi lido. */
export const coherenceVerdictSchema = Schema.Struct({
  variable: Schema.String,
  verdict: Schema.Literals(['coherent', 'not_coherent']),
  justification: Schema.String,
  executionId: Schema.String.check(Schema.isUUID()),
  resultHash: Schema.String,
});

export type ElasticityReading = typeof elasticityReadingSchema.Type;
export type ElasticityPoint = typeof elasticityPointSchema.Type;
export type ModelBehavior = typeof modelBehaviorSchema.Type;
export type ResponseCurve = typeof responseCurveSchema.Type;
export type ResponseCurvePoint = typeof responseCurvePointSchema.Type;
export type CoherenceVerdict = typeof coherenceVerdictSchema.Type;

/** Lê a seção de comportamento do modelo; resultados anteriores a ela não a possuem. */
export function modelBehavior(result: RegressionMethodResult): ModelBehavior | undefined {
  return Option.getOrUndefined(
    Schema.decodeUnknownOption(modelBehaviorSchema)(result['model_behavior']),
  );
}

/** Um veredito vale para o resultado que leu; outro resultado indica que o modelo mudou. */
export function isVerdictCurrent(
  verdict: CoherenceVerdict,
  execution: { readonly method: string; readonly resultHash: string | null } | undefined,
): boolean {
  return execution?.method === 'regression' && execution.resultHash === verdict.resultHash;
}
