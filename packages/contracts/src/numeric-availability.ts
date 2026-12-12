import {Schema} from 'effect';

/** Campos da regressão que o motor deixa sem valor quando a variância residual não é calculável. */
const numericAvailabilityFields=['f_statistic','model_p_value','p_values','studentized_residuals','confidence_intervals'] as const;
export type NumericAvailabilityField=typeof numericAvailabilityFields[number];

/** Diagnóstico `numeric_availability` da regressão: um motivo para todos os campos que ele lista. */
export const numericAvailabilitySchema=Schema.Struct({
  execution_status:Schema.Literal('completed'),
  unavailable_reason:Schema.String.check(Schema.isPattern(/\S/)),
  fields:Schema.Array(Schema.Literals(numericAvailabilityFields)).check(Schema.isMinLength(1)),
});
export type NumericAvailability=typeof numericAvailabilitySchema.Type;

/** Por que o motor deixou o campo sem valor, quando ele disse. */
export function numericUnavailableReason(result:{readonly diagnostics:{readonly numeric_availability?:NumericAvailability|undefined}},field:NumericAvailabilityField):string|null {
  const availability=result.diagnostics.numeric_availability;
  return availability?.fields.includes(field)?availability.unavailable_reason:null;
}
