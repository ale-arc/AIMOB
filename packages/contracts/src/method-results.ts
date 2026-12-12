import { Option, Schema } from 'effect';
import { reviewContractSchema,runtimeReviewRequirementsSchema } from './framing-requirements.js';
import { lognormalIntervalContractSchema,lognormalIntervalEvidenceSchema } from './lognormal-interval.js';
import { retransformationContractSchema,regressionRetransformationDetailsSchema } from './runtime-retransformation.js';
import { diagnosticsContractSchema,diagnosticsMarkersPresent,diagnosticsResultError } from './runtime-diagnostics.js';
import { numericAvailabilitySchema } from './numeric-availability.js';
import { inferenceContractSchema,inferenceEvidenceSchema,inferencePolicyDocumentSchema } from './runtime-inference-scope.js';
import { factorAssignmentSchema,factorReferenceKindSchema,factorSourceVersionSchema,factorSourcesContractSchema } from './runtime-factor-sources.js';

export type MethodJson=null|boolean|number|string|readonly MethodJson[]|{readonly [key:string]:MethodJson};
export const methodJsonSchema:Schema.Codec<MethodJson>=Schema.suspend(()=>Schema.Union([
  Schema.Null,Schema.Boolean,Schema.Finite,Schema.String,
  Schema.Array(methodJsonSchema),Schema.Record(Schema.String,methodJsonSchema),
]));
const jsonRecord=Schema.Record(Schema.String,methodJsonSchema);
function openStruct<const F extends Schema.Struct.Fields>(fields:F){return Schema.StructWithRest(Schema.Struct(fields),[Schema.Record(Schema.String,methodJsonSchema)]);}
const finiteRecord=Schema.Record(Schema.String,Schema.Finite);
const optionalFinite=Schema.optional(Schema.NullOr(Schema.Finite));
const nullableFinite=Schema.NullOr(Schema.Finite);
const nullableString=Schema.NullOr(Schema.String);
const optionalString=Schema.optional(nullableString);
const nullableFiniteRecord=Schema.Record(Schema.String,nullableFinite);
const matrix=Schema.Record(Schema.String,nullableFiniteRecord);
const optionalJson=Schema.optional(methodJsonSchema);
export const methodIntervalSchema=openStruct({low:Schema.Finite,high:Schema.Finite}).check(
  Schema.makeFilter(interval=>interval.low<=interval.high?undefined:'Intervalo com limites invertidos.'));
const projectionSchema=openStruct({
  subject_property_id:optionalString,designation:Schema.optional(Schema.String),
  point_estimate:Schema.Finite,
  confidence_interval:Schema.optional(Schema.NullOr(methodIntervalSchema)),
  prediction_interval:Schema.optional(Schema.NullOr(methodIntervalSchema)),
  interval_unavailable_reason:optionalString,
  lognormal_mean_interval:Schema.optional(lognormalIntervalEvidenceSchema),
  retransformation_details:Schema.optional(regressionRetransformationDetailsSchema),
}).check(Schema.makeFilter(projection=>
  projection.confidence_interval!=null||projection.interval_unavailable_reason?.trim()
    ?undefined:'Intervalo indisponível sem motivo.'));
const position=Schema.Natural.check(Schema.isGreaterThan(0));
const elementId=Schema.String.check(Schema.isNonEmpty());
/** Contribuição do elemento às somas de quadrados, na escala da regressão. */
export const elementVariationSchema=openStruct({
  initial:Schema.Finite,initial_percent:nullableFinite,
  residual:Schema.Finite,residual_percent:nullableFinite,
  explained:Schema.Finite,explained_percent:nullableFinite,
});
export const regressionObservationSchema=openStruct({
  position,element_id:elementId,
  observed_original:Schema.Finite,fitted_original:Schema.Finite,residual_original:Schema.Finite,
  relative_residual:optionalFinite,
  transformed_fitted:Schema.Finite,transformed_residual:Schema.Finite,leverage:Schema.Finite,
  studentized_internal:optionalFinite,studentized_external:optionalFinite,cooks_distance:optionalFinite,dffits:optionalFinite,
  /** Motivo das medidas de influência indefinidas da observação (alavancagem unitária, #54). */
  influence_unavailable_reason:Schema.optional(Schema.String.check(Schema.isNonEmpty())),
  variation:Schema.optional(elementVariationSchema),
});
const notExaminedSchema=Schema.Array(openStruct({position,element_id:elementId,reason:Schema.String}));
const sanitationSuggestionSchema=openStruct({
  position,element_id:elementId,statistic:Schema.Finite,threshold:Schema.optional(Schema.Finite),
  automatic_exclusion:Schema.Literal(false),
});
const familyIdentity={criterion:Schema.String,label:Schema.String,threshold:Schema.Finite};
/** Família de critério: examinou a amostra ou declara cada elemento como valor não examinável. */
const sanitationFamily=<const F extends Schema.Struct.Fields>(comparison:F)=>Schema.Union([
  openStruct({...familyIdentity,...comparison,status:Schema.Literal('examined'),suggestions:Schema.Array(sanitationSuggestionSchema),
    not_examined:Schema.optional(notExaminedSchema)}),
  openStruct({...familyIdentity,...comparison,status:Schema.Literal('not_examinable'),reason:Schema.String.check(Schema.isNonEmpty()),
    not_examined:notExaminedSchema.check(Schema.isMinLength(1))}),
]);
/** Contrato das sugestões (urban-linear-sanitation@1.0.0): a família publica o operador do limiar. */
export const SANITATION_CONTRACT={version:'1.0.0',sha256:'04d97de212fb8c464a64b5724bf54956d52f76eae211ad191f2a5ccfb58d9b95'} as const;
const sampleHash=Schema.String.check(Schema.isPattern(/^[0-9a-f]{64}$/));
const currentSanitationSchema=openStruct({
  contract:Schema.Struct({version:Schema.Literal(SANITATION_CONTRACT.version),sha256:Schema.Literal(SANITATION_CONTRACT.sha256)}),
  sample_hash:sampleHash,
  families:Schema.Array(sanitationFamily({operator:Schema.Literals(['>=','>','<']),absolute:Schema.Boolean}).check(
    Schema.makeFilter(({criterion,operator,absolute})=>operator==='>'||absolute===(operator==='>=')
      ?undefined:`Família ${criterion}: operador fora do contrato das sugestões.`))),
});
/** Forma anterior ao contrato: a família traz só o limiar. */
const undeclaredOperatorSanitationSchema=openStruct({
  contract:Schema.optionalKey(Schema.Never),sample_hash:sampleHash,
  families:Schema.Array(sanitationFamily({operator:Schema.optionalKey(Schema.Never),absolute:Schema.optionalKey(Schema.Never)})),
});
/** Forma anterior ao saneamento guiado, mantida para ler execuções históricas. */
const legacySanitationSchema=openStruct({criteria:Schema.String,suggestions:Schema.Array(sanitationSuggestionSchema),families:Schema.optionalKey(Schema.Never)});
export const sanitationSuggestionsSchema=Schema.Union([currentSanitationSchema,undeclaredOperatorSanitationSchema,legacySanitationSchema]);
const plotPoint={position,element_id:elementId};
const currentPlotsSchema=openStruct({
  residual_vs_fitted:Schema.Array(openStruct({...plotPoint,fitted:Schema.Finite,residual:Schema.Finite,studentized_internal:nullableFinite})),
  studentized_band:openStruct({low:Schema.Finite,high:Schema.Finite}),
  normal_qq:Schema.Array(openStruct({...plotPoint,theoretical_quantile:Schema.Finite,sample_quantile:Schema.Finite})),
  normal_qq_unavailable_reason:nullableString,
  adherence:Schema.Array(openStruct({...plotPoint,observed:Schema.Finite,estimated:Schema.Finite})),
  adherence_axes:openStruct({abscissa:Schema.Literal('observed'),ordinate:Schema.Literal('estimated')}),
  ordered_residuals:Schema.Array(openStruct({...plotPoint,order:position,fitted:Schema.Finite,residual:Schema.Finite})),
});
const legacyPlotsSchema=openStruct({
  residual_vs_fitted:Schema.Array(openStruct({position,fitted:Schema.Finite,residual:Schema.Finite})),
  normal_qq:Schema.Array(openStruct({position,theoretical_quantile:Schema.Finite,sample_quantile:Schema.Finite})),
  adherence:Schema.optionalKey(Schema.Never),
});
export const diagnosticPlotsSchema=Schema.Union([currentPlotsSchema,legacyPlotsSchema]);
export type RegressionDiagnosticPlots=typeof currentPlotsSchema.Type;
export type RegressionSanitation=typeof currentSanitationSchema.Type|typeof undeclaredOperatorSanitationSchema.Type;
export type SanitationFamily=RegressionSanitation['families'][number];
export type RegressionObservation=typeof regressionObservationSchema.Type;
/** Séries e sugestões por elemento; execuções anteriores ao saneamento guiado devolvem null. */
export function elementExamination(result:{diagnostic_plots:typeof diagnosticPlotsSchema.Type;sanitation_suggestions:typeof sanitationSuggestionsSchema.Type}){
  const plots=result.diagnostic_plots,sanitation=result.sanitation_suggestions;
  if(!('adherence' in plots)||!('families' in sanitation))return null;
  return {plots:plots as RegressionDiagnosticPlots,sanitation:sanitation as RegressionSanitation};
}
/** Indisponível só com motivo: nunca um 0 % ou um 0 silencioso no lugar da grandeza. */
const availableOrExplained=<T extends {readonly available:boolean;readonly unavailable_reason:string|null}>(
  missing:(block:T)=>boolean)=>Schema.makeFilter((block:T)=>{
  if(!block.available)return block.unavailable_reason?.trim()?undefined:'Diagnóstico indisponível sem motivo.';
  return missing(block)?'Diagnóstico disponível sem a grandeza.':undefined;
});
/**
 * Diagnóstico complementar da regressão (#725), descritivo: não alimenta grau, compliance
 * nem enquadramento. Resíduo padronizado = resíduo transformado ÷ desvio-padrão da regressão.
 * Faixa de normalidade: o resíduo no limite está dentro dela, empate dentro de
 * 64·ε·max(|valor|, |limite|) (ADR 0053).
 * Ajuste na escala de Y: R² = 1 − SQres/SQtot, correlação = √R², desvio-padrão = √(SQres/(n − p)).
 */
export const complementaryDiagnosticsSchema=Schema.Struct({
  normality_bands:Schema.Struct({
    available:Schema.Boolean,unavailable_reason:nullableString,total:Schema.Natural,
    bands:Schema.Array(Schema.Struct({
      limit:Schema.Finite,count:Schema.NullOr(Schema.Natural),
      observed_percent:nullableFinite,theoretical_percent:Schema.Finite,
    })),
  }).check(availableOrExplained(block=>block.bands.some(band=>band.count==null||band.observed_percent==null))),
  correlations:Schema.Struct({
    scale:Schema.Literal('transformed'),variables:Schema.Array(Schema.String),isolated:matrix,
    high_threshold:Schema.Finite,
    high_pairs:Schema.Array(Schema.Struct({first:Schema.String,second:Schema.String,value:Schema.Finite})),
    partial_unavailable_reason:nullableString,
  }),
  estimate_scale_fit:Schema.Struct({
    available:Schema.Boolean,unavailable_reason:nullableString,
    r_squared:nullableFinite,correlation:nullableFinite,standard_deviation:nullableFinite,
    degrees_of_freedom:Schema.Finite,
  }).check(availableOrExplained(block=>block.r_squared==null||block.standard_deviation==null)),
});
export type ComplementaryDiagnostics=typeof complementaryDiagnosticsSchema.Type;
const regressionFields={
  engine_version:Schema.String,policy:methodJsonSchema,input_hash:Schema.String,
  confidence_level:optionalFinite,confidence_percent:optionalFinite,
  observation_count:Schema.Natural,degrees_of_freedom:Schema.Finite,
  coefficients:finiteRecord,standard_errors:nullableFiniteRecord,p_values:nullableFiniteRecord,
  r_squared:Schema.Finite,multiple_correlation_coefficient:Schema.Finite,adjusted_r_squared:Schema.Finite,
  f_statistic:nullableFinite,model_p_value:nullableFinite,
  fitted_values:Schema.Array(Schema.Finite),residuals:Schema.Array(Schema.Finite),
  diagnostics:openStruct({numeric_availability:Schema.optional(numericAvailabilitySchema)}),
  dependent_transformation:Schema.String,retransformation_method:Schema.String,retransformation_details:optionalJson,
  transformed_fitted_values:Schema.Array(Schema.Finite),transformed_residuals:Schema.Array(Schema.Finite),
  transformations:Schema.Record(Schema.String,Schema.String),descriptive_statistics:jsonRecord,
  frequency_distributions:Schema.optional(jsonRecord),correlation_matrix:matrix,partial_correlation_matrix:Schema.optional(matrix),
  complementary_diagnostics:Schema.optional(complementaryDiagnosticsSchema),
  anova:methodJsonSchema,coefficient_statistics:jsonRecord,robust_inference:optionalJson,
  observations:Schema.Array(regressionObservationSchema),sanitation_suggestions:sanitationSuggestionsSchema,
  diagnostic_plots:diagnosticPlotsSchema,fit_statistics:methodJsonSchema,
  elasticities:nullableFiniteRecord,sample_ranges:jsonRecord,projection:Schema.optional(Schema.NullOr(projectionSchema)),
  compliance:optionalJson,projections:Schema.optional(Schema.Array(projectionSchema)),
  inference_contract:Schema.optional(inferenceContractSchema),inference_scope:Schema.optional(inferenceEvidenceSchema),
  policy_document:Schema.optional(inferencePolicyDocumentSchema),
  diagnostics_contract:Schema.optional(diagnosticsContractSchema),
  numerical_contract:Schema.optional(Schema.Struct({version:Schema.Literal('1.0.0'),sha256:Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/))})),
  retransformation_contract:Schema.optional(retransformationContractSchema),
  lognormal_interval_contract:Schema.optional(lognormalIntervalContractSchema),
  dependent_inverse_branch:Schema.optional(Schema.Literals(['positive','negative'])),
  review_contract:Schema.optional(reviewContractSchema),
  review_requirements:Schema.optional(runtimeReviewRequirementsSchema),
};
export const regressionMethodResultSchema=openStruct(regressionFields).check(
  Schema.makeFilter(result=>{
    const ids=new Set<string>();
    for(const projection of result.projections??[]){
      const id=projection.subject_property_id;
      if(id!=null){if(!id.trim()||ids.has(id))return 'Identidade de avaliando ausente ou duplicada.';ids.add(id);}
    }
    if((result.engine_version==='2.10.0'||result.engine_version==='2.11.0')&&!result.numerical_contract)return 'Produtor 2.10+ exige o contrato numérico.';
    if(result.engine_version==='2.11.0'&&(!result.review_contract||!result.review_requirements))return 'Produtor 2.11 exige contrato e requisitos de revisão.';
    if(result.review_contract||result.review_requirements){
      const requirements=result.review_requirements;
      if(!result.review_contract||!requirements||result.review_contract.sha256!==requirements.contract.sha256||!result.inference_contract||!result.diagnostics_contract||!result.numerical_contract)return 'Revisão exige requisitos, referências de inferência e diagnósticos completos.';
    }
    if(result.retransformation_contract&&!result.numerical_contract)return 'Contrato de retransformação exige o contrato numérico compartilhado.';
    const projections=[...(result.projections??[]),...(result.projection?[result.projection]:[])];
    if(result.retransformation_method==='smearing'){
      if(result.retransformation_contract?.version!=='1.1.0')return 'Smearing de Duan exige o contrato de retransformação 1.1.0.';
      if(projections.some(projection=>projection.confidence_interval!=null))return 'Smearing de Duan publicado com IC clássico, que ele não qualifica.';
    }
    if(result.lognormal_interval_contract){
      if(result.retransformation_method!=='lognormal_mean'||!['log','log10'].includes(result.dependent_transformation)||!result.retransformation_contract||!result.inference_contract)return 'Família do IC lognormal exige contratos e escala próprios.';
      for(const projection of projections){
        const candidate=projection.lognormal_mean_interval;
        if(!candidate||candidate.contract.sha256!==result.lognormal_interval_contract.sha256||candidate.inputs.source_log_base!==result.dependent_transformation||candidate.inputs.degrees_of_freedom!==result.degrees_of_freedom||projection.confidence_interval!=null)return 'Região candidata não corresponde à execução ou foi publicada como IC qualificado.';
      }
    }else if(projections.some(projection=>projection.lognormal_mean_interval))return 'Evidência lognormal sem contrato próprio.';
    if(result.engine_version==='2.9.0'&&!result.diagnostics_contract)return 'Produtor 2.9 exige contrato de diagnósticos.';
    if(result.diagnostics_contract){
      if(!result.inference_contract||!result.inference_scope||!result.policy_document)return 'Diagnósticos exigem contrato de inferência com política efetiva.';
      const error=diagnosticsResultError(result);if(error)return error;
    }else if(diagnosticsMarkersPresent(result))return 'Diagnósticos complementares sem contrato próprio congelado.';
    return undefined;
  }));
/** Sinal de cada regressora na escala original, lido sobre a amostra (model-search-table). */
const searchSignReadingSchema=openStruct({
  sign:Schema.NullOr(Schema.Literals(['positive','negative','zero'])),
  contrary_to_expected:Schema.Boolean,unavailable_reason:optionalString,
}).check(Schema.makeFilter(reading=>
  reading.sign!=null||reading.unavailable_reason?.trim()?undefined:'Sinal indefinido sem motivo.'));
/** Projeção do avaliando pelo candidato: a da regressão do mesmo modelo, ou o motivo da ausência. */
const searchProjectionSchema=Schema.Union([
  projectionSchema,
  openStruct({
    subject_property_id:optionalString,designation:Schema.optional(Schema.String),
    point_estimate:Schema.Null,confidence_interval:Schema.Null,
    unavailable_reason:Schema.String.check(Schema.isNonEmpty()),
  }),
]);
/** Intercepto do candidato (model-search-table@1.1.0): sem sinal na escala original, com o motivo. */
const searchInterceptSchema=openStruct({
  coefficient:Schema.Finite,sign_not_applicable_reason:Schema.String.check(Schema.isPattern(/\S/)),
});
/** O que cada versão do contrato da mesa publica, e o produtor dela. */
const searchTableVersions={
  '1.0.0':{producer:'2.12.0',publishesIntercept:false},
  '1.1.0':{producer:'2.13.0',publishesIntercept:true},
} as const;
const searchTableContractSchema=Schema.Struct({
  version:Schema.Literals(['1.0.0','1.1.0']),sha256:Schema.String.check(Schema.isPattern(/^[a-f0-9]{64}$/)),
});
export const rankedModelSchema=openStruct({
  rank:Schema.Natural,dependent_transform:Schema.String,
  variables:Schema.Array(openStruct({key:Schema.String,transform:Schema.String})),
  aicc:Schema.Finite,aicc_original_scale:nullableFinite,delta_aicc:Schema.Finite,akaike_weight:Schema.Finite,
  evidence_classification:Schema.String,adjusted_r_squared:Schema.Finite,f_statistic:Schema.Finite,
  maximum_regressor_p_value:Schema.Finite,model_p_value:Schema.Finite,
  global_significance_at_5_percent:Schema.Boolean,regressors_significant_at_10_percent:Schema.Boolean,
  coefficients:finiteRecord,candidate_hash:Schema.String,
  intercept:Schema.optional(searchInterceptSchema),
  original_scale_signs:Schema.optional(Schema.Record(Schema.String,searchSignReadingSchema)),
  projections:Schema.optional(Schema.Array(searchProjectionSchema)),
});
export const modelSearchMethodResultSchema=openStruct({
  engine_version:Schema.String,profile:methodJsonSchema,dependent_transform:Schema.String,
  dependent_transforms:Schema.Array(Schema.String),ranking_metric:Schema.String,
  search_configuration:Schema.optionalKey(openStruct({
    dependent_variable:Schema.String,candidate_variables:Schema.Array(Schema.String),
    transforms_by_variable:Schema.Record(Schema.String,Schema.Array(Schema.String)),
    maximum_variables:Schema.Natural,result_limit:Schema.Natural,observation_count:Schema.Natural,
    expected_signs:Schema.Record(Schema.String,Schema.String),
    scale_budgets:Schema.Array(openStruct({transform:Schema.String,budget:Schema.Natural})),
  })),
  unavailable_reasons:Schema.optional(Schema.Record(Schema.String,Schema.String)),
  budget:Schema.Natural,total_candidates:Schema.Natural,evaluated_candidates:Schema.Natural,
  accepted_candidates:Schema.Natural,skipped_invalid_domain:Schema.Natural,skipped_singular:Schema.Natural,
  rejected_by_sign:Schema.Natural,truncated:Schema.Boolean,candidates:Schema.Array(rankedModelSchema),
  table_contract:Schema.optional(searchTableContractSchema),
}).check(Schema.makeFilter(result=>{
  const table=result.table_contract&&searchTableVersions[result.table_contract.version];
  if(table?table.producer!==result.engine_version:Object.values(searchTableVersions).some(({producer})=>producer===result.engine_version))return 'Produtor e contrato da mesa andam juntos.';
  const publishesIntercept=table?.publishesIntercept??false;
  if(result.candidates.some(c=>(c.intercept!=null)!==publishesIntercept))return 'O intercepto do candidato só existe no contrato da mesa que o publica (1.1.0).';
  if(!table&&result.candidates.some(c=>c.original_scale_signs||c.projections))return 'Mesa completa sem contrato próprio.';
  return undefined;
}));
const factorDiagnosticSchema=openStruct({
  name:Schema.String,statistic:optionalFinite,p_value:optionalFinite,status:Schema.String,
  execution_status:Schema.String,message:Schema.String,details:methodJsonSchema,
});
const factorElementSchema=openStruct({
  id:Schema.String,observed_unit_price:Schema.Finite,
  contributions:Schema.Array(openStruct({name:Schema.String,value:Schema.Finite,contribution:Schema.Finite,source_id:Schema.String})),
  contribution_sum:Schema.Finite,adjustment_multiplier:Schema.Finite,offer_factor:Schema.Finite,homogenized_unit_price:Schema.Finite,
});
const foundationSchema=openStruct({
  candidate_grade:nullableString,points:Schema.NullOr(Schema.Int),is_final:Schema.Boolean,
  missing_professional_items:Schema.Array(Schema.String),pending_additional_requirements:Schema.Array(Schema.String),
});
const factorComplianceSchema=openStruct({
  profile:methodJsonSchema,automatic_foundation_ceiling:nullableString,
  factor_set:openStruct({
    grade:nullableString,interval_source:Schema.String,interval:Schema.NullOr(methodIntervalSchema),
    elements:Schema.Array(openStruct({element_id:Schema.String,adjustment_multiplier:Schema.Finite,grade:nullableString})),
    outside_element_ids:Schema.Array(Schema.String),
  }),
  precision_grade:nullableString,precision_state:nullableString,precision_unclassified_reason:nullableString,
  interval_relative_width:nullableFinite,arbitration_interval:Schema.NullOr(methodIntervalSchema),
  admissible_value_interval:Schema.NullOr(methodIntervalSchema),unavailable_reasons:Schema.Record(Schema.String,Schema.String),
  foundation_framing:foundationSchema,is_final:Schema.Boolean,normative_warning:Schema.String,
  checks:Schema.Array(openStruct({
    id:Schema.String,label:Schema.String,reference:Schema.String,reference_id:Schema.String,status:Schema.String,
    impact:Schema.String,message:Schema.String,group:Schema.String,item_id:optionalString,candidate_grade:optionalString,
  })),
});
export const factorsMethodResultSchema=openStruct({
  input_hash:Schema.String,subject_property_id:optionalString,elements:Schema.Array(factorElementSchema),
  characterization:openStruct({kind:Schema.String,table3_item_id:Schema.String,foundation_grade_ceiling:nullableString,reason:Schema.String}),
  sanitation:openStruct({
    criterion:Schema.String,confidence_level:nullableFinite,
    rounds:Schema.Array(openStruct({
      round:Schema.Natural,active_element_ids:Schema.Array(Schema.String),mean:Schema.Finite,standard_deviation:Schema.Finite,
      candidate_element_id:Schema.String,candidate_deviation:Schema.Finite,statistic:nullableFinite,threshold:nullableFinite,
      decision:Schema.String,reason:Schema.String,
    })),
    excluded_element_ids:Schema.Array(Schema.String),stopped_by:Schema.String,
  }),
  diagnostics:Schema.Record(Schema.String,factorDiagnosticSchema),active_element_ids:Schema.Array(Schema.String),
  central_estimate:Schema.Finite,standard_deviation:Schema.Finite,mean_confidence_interval:methodIntervalSchema,
  confidence_level:Schema.Finite,compliance:factorComplianceSchema,
});
/** Frozen preparation: canonical sample, reference, price basis and source versions. */
export const factorFrozenPreparationSchema=openStruct({
    subjectId:Schema.String,referenceDate:Schema.String,canonicalSampleHash:Schema.String,
    reference:openStruct({kind:factorReferenceKindSchema,id:Schema.String,designation:Schema.String,justification:Schema.String}),
    contextKeys:openStruct({typologyKey:Schema.String,regionKey:Schema.String}),
    priceBasis:openStruct({dependentKey:Schema.String,label:Schema.String,unit:Schema.String,baseLabel:Schema.String,referenceBase:Schema.Finite,source:Schema.String,
      category:openStruct({kind:Schema.Literals(['unit','total']),baseKey:Schema.String,currencyUnit:Schema.String,baseUnit:Schema.String})}),
    elements:Schema.Array(openStruct({
      id:Schema.String,observedValue:nullableFinite,dataNature:nullableString,collectedAt:nullableString,source:Schema.String,
      excluded:Schema.Boolean,justification:Schema.String,baseValue:nullableFinite,assignment:Schema.NullOr(factorAssignmentSchema),
    })),
    sourceVersions:Schema.Array(factorSourceVersionSchema),
  });
/** Canonical factor preparation (producer 2.0.0): sample, reference and frozen sources, with no
 * homogenization, interval or adoptable estimate. */
export const factorPreparationResultSchema=openStruct({
  sources_contract:factorSourcesContractSchema,engine_version:Schema.Literal('2.0.0'),input_hash:Schema.String,
  subject_property_id:Schema.String,classification:Schema.Literal('source_preparation'),
  preparation:factorFrozenPreparationSchema,
  scientificQualification:openStruct({status:Schema.Literal('not_established'),reasons:Schema.Array(Schema.String)}),
  eligibility:openStruct({homogenization:Schema.Literal(false),precision:Schema.Literal(false),adoption:Schema.Literal(false),reasons:Schema.Array(Schema.String)}),
});
export type FactorPreparationResult=typeof factorPreparationResultSchema.Type;
const ids=Schema.Array(Schema.String);
const reasons=Schema.Array(Schema.String);
const computedState=Schema.Literals(['computed','unavailable']);
const decimalText=Schema.String.check(Schema.isPattern(/^-?\d+(?:\.\d+)?$/));
export const factorDispersionSchema=openStruct({
  state:computedState,reasons,elementIds:ids,count:Schema.Natural,mean:nullableFinite,sampleVariance:nullableFinite,
  sampleStandardDeviation:nullableFinite,coefficientOfVariationPercent:nullableFinite,
}).check(Schema.makeFilter(dispersion=>dispersion.count===dispersion.elementIds.length?undefined:'Contagem não corresponde ao conjunto congelado.'));
export type FactorDispersion=typeof factorDispersionSchema.Type;
const factorSourceRefSchema=openStruct({sourceId:Schema.String,version:Schema.Natural,hash:Schema.String});
const adjustmentIntervalSchema=openStruct({state:computedState,lower:decimalText,upper:decimalText,satisfied:Schema.NullOr(Schema.Boolean),violatingIds:ids,reasons});
const homogenizationFields={
  sources_contract:factorSourcesContractSchema,input_hash:Schema.String,subject_property_id:Schema.String,
  classification:Schema.Literal('limited_homogenization'),preparation:factorFrozenPreparationSchema,
  attribute_units:Schema.Record(Schema.String,Schema.String),text_keys:ids,
  homogenization:openStruct({state:computedState,reasons,elements:Schema.Array(openStruct({
    elementId:Schema.String,observedValue:Schema.Finite,offer:openStruct({value:Schema.Finite,justification:Schema.String}),
    offerAdjustedValue:Schema.Finite,additiveMultiplier:decimalText,combinedMultiplier:Schema.Finite,homogenizedValue:Schema.Finite,
    factors:Schema.Array(openStruct({characteristicKey:Schema.String,value:Schema.Finite,delta:decimalText,sourceRef:factorSourceRefSchema,
      isolatedHomogenizedValue:Schema.Finite,priceContribution:Schema.Finite})),
  }))}),
  analysis:openStruct({activeIds:ids,original:factorDispersionSchema,offerAdjusted:factorDispersionSchema,homogenized:factorDispersionSchema,
    isolated:Schema.Array(openStruct({characteristicKey:Schema.String,dispersion:factorDispersionSchema,
      prices:Schema.Array(openStruct({elementId:Schema.String,value:Schema.Finite,applied:Schema.Boolean}))}))}),
  exclusionEffect:openStruct({allRecordedIds:ids,excludedIds:ids,originalAllRecorded:factorDispersionSchema,originalActive:factorDispersionSchema,reason:Schema.String}),
  normativeComponents:openStruct({
    profile:openStruct({profileId:Schema.Literal('NBR14653-2'),profileVersion:Schema.Literal('2011.v5'),
      profileHash:Schema.Literal('9b5744046b6b39af46805c43a4ee0f9b696eee9d3eca56f6b74f9c9ad5d9c151'),label:Schema.String}),
    b22Alerts:Schema.Array(openStruct({elementId:Schema.String,characteristicKey:Schema.String,value:Schema.Finite,sourceRef:factorSourceRefSchema,
      lower:decimalText,upper:decimalText,referenceId:Schema.String,reason:Schema.String})),
    adjustmentIntervals:openStruct({referenceId:Schema.String,itemId:Schema.Literal('4'),smallSampleOverride:Schema.Boolean,
      III:adjustmentIntervalSchema,II:adjustmentIntervalSchema,I:adjustmentIntervalSchema}),
  }),
  scientificQualification:openStruct({status:Schema.Literal('not_established'),reasons}),
  eligibility:openStruct({homogenization:Schema.Literal(false),precision:Schema.Literal(false),adoption:Schema.Literal(false),reasons}),
};
/** Current homogenization contract (urban-factor-homogenization 1.0.1, producer 2.1.1). */
export const factorHomogenizationContract={version:'1.0.1',sha256:'530d37b78d5734f12a08e8df8da7abeb46ca13f04bf477f69c33532879f8c9ec'} as const;
/** Limited additive homogenization over the frozen preparation: never adoptable, no interval. The
 * historical 1.0.0 record (producer 2.1.0) stays readable; identities never cross. */
export const factorHomogenizationResultSchema=Schema.Union([
  openStruct({...homogenizationFields,engine_version:Schema.Literal('2.1.0'),homogenization_contract:openStruct({version:Schema.Literal('1.0.0'),
    sha256:Schema.Literal('86a1ba2c6ab32ae5b9e6024f9ec0ad8e23cc941814854e92496ab77962a0b023')})}),
  openStruct({...homogenizationFields,engine_version:Schema.Literal('2.1.1'),homogenization_contract:openStruct({version:Schema.Literal(factorHomogenizationContract.version),
    sha256:Schema.Literal(factorHomogenizationContract.sha256)})}),
]).check(Schema.makeFilter(result=>{
  const same=(left:readonly string[],right:readonly string[])=>left.length===right.length&&left.every((id,index)=>id===right[index]);
  const active=result.preparation.elements.filter(element=>!element.excluded).map(element=>element.id);
  const {analysis,homogenization}=result;
  if(result.subject_property_id!==result.preparation.subjectId||!same(active,analysis.activeIds))return 'Análise não corresponde ao avaliando e ao conjunto ativo congelados.';
  if([analysis.original,analysis.offerAdjusted,analysis.homogenized,...analysis.isolated.map(effect=>effect.dispersion)].some(dispersion=>!same(dispersion.elementIds,active)))
    return 'Comparação exige exatamente o mesmo conjunto de comparáveis.';
  if(homogenization.state==='computed'?!same(homogenization.elements.map(row=>row.elementId),active):homogenization.elements.length>0)
    return 'Estado matemático não corresponde ao conjunto congelado.';
  return undefined;
}));
export type FactorHomogenizationResult=typeof factorHomogenizationResultSchema.Type;
/** Current Chauvenet preview contract and criterion (urban-factor-sanitation-preview 1.0.0). */
export const factorSanitationPreviewContract={version:'1.0.0',sha256:'9ca28f3af76c3f3480634f2ae5b154945c48a8dec82328a20c945439c9bdbf63'} as const;
export const factorSanitationCriterion={criterionId:'chauvenet-candidate',criterionVersion:'1.0.0',criterionHash:'5e7426b6aede42518d49d55bb37a648ec01dcf51d87ddba19764782d7d1d254a'} as const;
const previewContractSchema=openStruct({version:Schema.Literal(factorSanitationPreviewContract.version),sha256:Schema.Literal(factorSanitationPreviewContract.sha256)});
const previewCriterionSchema=openStruct({criterionId:Schema.Literal(factorSanitationCriterion.criterionId),
  criterionVersion:Schema.Literal(factorSanitationCriterion.criterionVersion),criterionHash:Schema.Literal(factorSanitationCriterion.criterionHash)});
/** Explicit selection the professional sends to start the preview; there is no default. */
export const factorSanitationPreviewSelection={contract:factorSanitationPreviewContract,criterion:factorSanitationCriterion} as const;
export type FactorSanitationPreviewSelection=typeof factorSanitationPreviewSelection;
const previewStops=Schema.Literals(['criterion_met','operational_floor','insufficient','degenerate','numerically_unavailable','input_unavailable','operational_limit']);
const previewRoundSchema=openStruct({
  index:Schema.Int.check(Schema.isGreaterThanOrEqualTo(1)),inputIds:ids,inputStateHash:Schema.String,count:Schema.Natural,
  mean:nullableFinite,sampleVariance:nullableFinite,sampleStandardDeviation:nullableFinite,criticalZ:nullableFinite,z:nullableFinite,
  candidate:Schema.NullOr(openStruct({elementId:Schema.String,canonicalPosition:Schema.Natural,value:Schema.Finite,distance:Schema.Finite})),
  expectedCount:openStruct({state:Schema.Literals(['computed','unavailable','not_examined']),value:nullableFinite,reason:nullableString}).check(Schema.makeFilter(count=>
    (count.state==='computed')===(count.value!==null)?undefined:'Contagem esperada só tem valor quando calculada.')),
  decision:Schema.Literals(['remove_simulated','retain','not_examined']),stopReason:Schema.NullOr(previewStops),outputIds:ids,outputStateHash:Schema.String,
});
/** Read-only Chauvenet preview over the current homogenization: simulated removals only, never
 * acts, interval, precision or adoption. The trajectory must chain from the frozen rows. */
export const factorSanitationPreviewResultSchema=openStruct({
  sources_contract:factorSourcesContractSchema,sanitation_preview_contract:previewContractSchema,criterion_ref:previewCriterionSchema,
  engine_version:Schema.Literal('3.0.0'),input_hash:Schema.String,subject_property_id:Schema.String,classification:Schema.Literal('sanitation_preview'),
  preparation:factorFrozenPreparationSchema,homogenizationEvidence:factorHomogenizationResultSchema,
  preview:openStruct({state:previewStops,reasons,initialState:openStruct({canonicalSampleHash:Schema.String,rows:Schema.Array(openStruct({elementId:Schema.String}))}),
    initialStateHash:Schema.String,rounds:Schema.Array(previewRoundSchema),finalIds:ids,finalStateHash:Schema.String}),
  scientificQualification:openStruct({status:Schema.Literal('not_established'),reasons}),
  eligibility:openStruct({preview:Schema.Literal(false),acts:Schema.Literal(false),precision:Schema.Literal(false),adoption:Schema.Literal(false),reasons}),
}).check(Schema.makeFilter(result=>{
  const same=(left:readonly string[],right:readonly string[])=>left.length===right.length&&left.every((id,index)=>id===right[index]);
  const {preview,homogenizationEvidence:evidence}=result;
  if(evidence.engine_version!=='2.1.1'||result.subject_property_id!==result.preparation.subjectId||result.subject_property_id!==evidence.subject_property_id
    ||preview.initialState.canonicalSampleHash!==result.preparation.canonicalSampleHash)return 'Prévia exige a evidência corrente e a mesma preparação congelada.';
  const rows=preview.initialState.rows.map(row=>row.elementId);
  if(!same(rows,evidence.homogenization.elements.map(row=>row.elementId)))return 'Estado inicial diverge das linhas homogeneizadas congeladas.';
  if(preview.rounds.length>64)return 'Prévia excede o limite de rodadas.';
  let current:readonly string[]=rows;let stateHash=preview.initialStateHash;
  for(const [index,round] of preview.rounds.entries()){
    if(round.index!==index+1||round.count!==round.inputIds.length||!same(round.inputIds,current)||round.inputStateHash!==stateHash)return 'Rodada não corresponde ao estado de entrada publicado.';
    if(round.stopReason&&(index!==preview.rounds.length-1||round.stopReason!==preview.state))return 'Parada publicada encerra a trajetória e conserva seu estado final.';
    if(round.candidate&&(rows[round.candidate.canonicalPosition]!==round.candidate.elementId||!round.inputIds.includes(round.candidate.elementId)))return 'Candidato diverge da ordem canônica congelada.';
    const removed=round.decision==='remove_simulated'?round.candidate?.elementId:undefined;
    if(round.decision==='remove_simulated'&&!removed)return 'Retirada simulada exige candidato.';
    if(!same(round.outputIds,current.filter(id=>id!==removed))||(!removed&&round.outputStateHash!==round.inputStateHash))return 'Rodada diverge da retirada simulada ou do estado preservado.';
    current=round.outputIds;stateHash=round.outputStateHash;
  }
  return same(preview.finalIds,current)&&preview.finalStateHash===stateHash?undefined:'Estado final diverge da trajetória.';
}));
export type FactorSanitationPreviewResult=typeof factorSanitationPreviewResultSchema.Type;
/** A factors execution is the historical treatment, the canonical preparation, the limited
 * homogenization over that preparation or the read-only Chauvenet preview over it. */
/** Current IC80 contract and family (urban-factor-mean-interval 1.1.0, producer 4.1.0, #47):
 * qualified inside the studied scope, evidence outside it. */
export const factorMeanIntervalContract={version:'1.1.0',sha256:'aae924ddba94d0906032413d7dfd79d2cbb0757017bc776075777ac5d10153f0'} as const;
export const factorMeanIntervalFamily={familyId:'student-mean-ic80-candidate',familyVersion:'1.1.0',familyHash:'abb73018a15da6d346c03759e788990cf4c0856d8256b663929117e8ea44946a'} as const;
/** Contract 1.0.0, read only as prior to the qualification: never promoted. */
export const factorMeanIntervalHistoricalContract={version:'1.0.0',sha256:'6673790e59589fea74975645906c6687ef6bb02a925d4f713c7fe8c3602a44de'} as const;
export const factorMeanIntervalHistoricalFamily={familyId:'student-mean-ic80-candidate',familyVersion:'1.0.0',familyHash:'3089f4820c118b60007abac6087ef580cb86e2aaf4860e505b9ba2846eb3d52a'} as const;
/** Explicit selection of the IC80 candidate; the professional names both, nothing is default. */
export const factorMeanIntervalSelection={contract:factorMeanIntervalContract,familyRef:factorMeanIntervalFamily} as const;
export type FactorMeanIntervalSelection=typeof factorMeanIntervalSelection;
export const factorMeanIntervalNumberSchema=Schema.Union([
  openStruct({state:Schema.Literal('computed'),value:Schema.Finite,reason:Schema.Null}),
  openStruct({state:Schema.Literal('unavailable'),value:Schema.Null,reason:Schema.String.check(Schema.isNonEmpty())}),
]);
/** Os dois limites faltam juntos, e o motivo do intervalo explica ambos. */
const meanIntervalSchema=<const F extends Schema.Struct.Fields>(fields:F)=>Schema.Union([
  openStruct({state:Schema.Literal('computed'),lower:Schema.Finite,upper:Schema.Finite,reason:Schema.Null,...fields}),
  openStruct({state:Schema.Literal('unavailable'),lower:Schema.Null,upper:Schema.Null,reason:Schema.String.check(Schema.isNonEmpty()),...fields}),
]);
export const factorMeanIntervalIntervalSchema=meanIntervalSchema({});
export const factorMeanIntervalCandidateSchema=meanIntervalSchema({nominalConfidence:Schema.Literal(0.8),estimand:Schema.Literal('arithmetic_mean_in_declared_reference')});
export const factorMeanIntervalIntersectionSchema=meanIntervalSchema({inheritsCoverage:Schema.Literal(false)});
const factRefSchema=openStruct({id:Schema.String,hash:Schema.String});
const contractOf=(contract:{version:string;sha256:string})=>openStruct({version:Schema.Literal(contract.version),sha256:Schema.Literal(contract.sha256)});
const familyOf=(family:{familyId:string;familyVersion:string;familyHash:string})=>openStruct({familyId:Schema.Literal(family.familyId),familyVersion:Schema.Literal(family.familyVersion),familyHash:Schema.Literal(family.familyHash)});
const precisionGrade=Schema.Literals(['III','II','I','not_enquadrado']);
/** IC80 of the arithmetic mean over the current homogenization. A 1.0.0 result is evidence only;
 * a 1.1.0 result opens precision, central adoption and the report conclusion only when the
 * engine qualified it inside the studied scope, and all of them together. */
export const factorMeanIntervalResultSchema=openStruct({
  sources_contract:factorSourcesContractSchema,
  homogenization_contract:openStruct({version:Schema.Literal(factorHomogenizationContract.version),sha256:Schema.Literal(factorHomogenizationContract.sha256)}),
  mean_interval_contract:Schema.Union([contractOf(factorMeanIntervalContract),contractOf(factorMeanIntervalHistoricalContract)]),
  family_ref:Schema.Union([familyOf(factorMeanIntervalFamily),familyOf(factorMeanIntervalHistoricalFamily)]),
  scope:openStruct({currentHead:openStruct({appraisalId:Schema.String,revision:Schema.Int,documentHash:Schema.String,canonicalSampleHash:Schema.String}),
    actRefs:Schema.Array(factRefSchema),receiptRefs:Schema.Array(factRefSchema),factorTreatment:Schema.Literals(['not_established','engine_assessed']),
    sanitation:Schema.optional(openStruct({kind:Schema.Literals(['none','chauvenet_confirmed_prefix','out_of_scope'])}))}),
  preparation:factorFrozenPreparationSchema,attribute_units:Schema.Record(Schema.String,Schema.String),text_keys:ids,
  engine_version:Schema.Literals(['4.0.0','4.1.0']),input_hash:Schema.String,subject_property_id:Schema.String,classification:Schema.Literals(['limited_mean_interval','qualified_mean_interval']),
  homogenizationEvidence:factorHomogenizationResultSchema,
  meanInterval:openStruct({
    state:Schema.Literals(['computed_limited','input_unavailable','insufficient','degenerate','numerically_unavailable']),count:Schema.Natural,activeIds:ids,
    center:factorMeanIntervalNumberSchema,sampleVariance:factorMeanIntervalNumberSchema,sampleStandardDeviation:factorMeanIntervalNumberSchema,degreesOfFreedom:factorMeanIntervalNumberSchema,quantile:factorMeanIntervalNumberSchema,halfWidth:factorMeanIntervalNumberSchema,
    candidateInterval:factorMeanIntervalCandidateSchema,
    profileBand:factorMeanIntervalIntervalSchema,
    intersection:factorMeanIntervalIntersectionSchema,
    originalRelativeWidthPercent:factorMeanIntervalNumberSchema,
    precision:openStruct({state:Schema.Literals(['not_qualified','qualified']),candidateGrade:Schema.NullOr(precisionGrade),qualifiedGrade:Schema.NullOr(precisionGrade),referenceId:Schema.String,reason:Schema.String}),
    foundation:openStruct({state:Schema.Literal('pending'),actualGrade:Schema.Null,favorableCeiling:Schema.Null,documentaryEvidence:Schema.Literal('not_resolved_by_engine'),reason:Schema.String}),
    target:openStruct({correspondence:Schema.Literals(['declared_same_property','unqualified_paradigm']),conversion:Schema.Literal('not_performed'),reason:Schema.String}),
  }),
  scientificQualification:openStruct({status:Schema.Literals(['not_established','qualified_in_scope']),coverage:Schema.optional(Schema.NullOr(Schema.Literals(['nominal','conditional']))),
    outOfScope:Schema.optional(Schema.Array(Schema.String)),limitations:Schema.optional(Schema.Array(Schema.String)),reasons}),
  eligibility:openStruct({precision:Schema.Boolean,pointAdoption:Schema.Boolean,intervalAdoption:Schema.Boolean,reportConclusion:Schema.Boolean,reasons}),
}).check(Schema.makeFilter(result=>{
  const same=(left:readonly string[],right:readonly string[])=>left.length===right.length&&left.every((id,index)=>id===right[index]);
  const {homogenizationEvidence:evidence,meanInterval:mean,eligibility}=result;
  const current=result.mean_interval_contract.version===factorMeanIntervalContract.version;
  if(result.family_ref.familyVersion!==result.mean_interval_contract.version||result.engine_version!==(current?'4.1.0':'4.0.0')
    ||result.scope.factorTreatment!==(current?'engine_assessed':'not_established')||(result.scope.sanitation===undefined)===current)
    return 'Contrato, família, produtor e escopo do IC80 precisam ser da mesma versão.';
  const qualified=current&&result.scientificQualification.status==='qualified_in_scope';
  if(!current&&result.scientificQualification.status!=='not_established')
    return 'Resultado anterior à qualificação nunca é promovido.';
  if([eligibility.precision,eligibility.pointAdoption,eligibility.intervalAdoption,eligibility.reportConclusion].some(flag=>flag!==qualified)
    ||result.classification!==(qualified?'qualified_mean_interval':'limited_mean_interval')
    ||mean.precision.state!==(qualified?'qualified':'not_qualified')
    ||mean.precision.qualifiedGrade!==(qualified?mean.precision.candidateGrade:null))
    return 'Precisão, adoção e conclusão só se abrem juntas, com o IC80 qualificado e a precisão de I.';
  if(evidence.engine_version!=='2.1.1'||result.subject_property_id!==result.preparation.subjectId||result.subject_property_id!==evidence.subject_property_id)
    return 'IC80 exige a evidência corrente do mesmo avaliando e da preparação congelada.';
  if(result.scope.currentHead.canonicalSampleHash!==result.preparation.canonicalSampleHash||mean.count!==mean.activeIds.length||!same(mean.activeIds,evidence.analysis.activeIds))
    return 'Escopo e conjunto efetivo divergem da amostra confirmada publicada.';
  return undefined;
}));
export type FactorMeanIntervalResult=typeof factorMeanIntervalResultSchema.Type;
export const factorsExecutionResultSchema=Schema.Union([factorPreparationResultSchema,factorHomogenizationResultSchema,factorSanitationPreviewResultSchema,factorMeanIntervalResultSchema,factorsMethodResultSchema]);
type FactorsExecutionResult=FactorsMethodResult|FactorPreparationResult|FactorHomogenizationResult|FactorSanitationPreviewResult|FactorMeanIntervalResult;
export function isFactorMeanInterval(result:FactorsExecutionResult):result is FactorMeanIntervalResult{
  return result.classification==='limited_mean_interval'||result.classification==='qualified_mean_interval';
}
export function isFactorSanitationPreview(result:FactorsExecutionResult):result is FactorSanitationPreviewResult{
  return result.classification==='sanitation_preview';
}
export function isFactorPreparation(result:FactorsExecutionResult):result is FactorPreparationResult{
  return result.classification==='source_preparation';
}
export function isFactorHomogenization(result:FactorsExecutionResult):result is FactorHomogenizationResult{
  return result.classification==='limited_homogenization';
}
export type RegressionMethodResult=typeof regressionMethodResultSchema.Type;
export type ModelSearchMethodResult=typeof modelSearchMethodResultSchema.Type;
export type FactorsMethodResult=typeof factorsMethodResultSchema.Type;

const occurrencesViewSchema=openStruct({details:openStruct({
  threshold:Schema.Finite,occurrences:Schema.Array(openStruct({element_id:elementId,statistic:Schema.Finite})),
})});
/** Ocorrências de atípico ou influente pelo elemento; execução sem identificação devolve null. */
export function diagnosticOccurrences(result:RegressionMethodResult,key:'outliers'|'influence'){
  const view=Option.getOrUndefined(Schema.decodeUnknownOption(occurrencesViewSchema)(result.diagnostics[key]));
  return view?{threshold:view.details.threshold,occurrences:view.details.occurrences}:null;
}
const rangeViewSchema=openStruct({minimum:Schema.Finite,maximum:Schema.Finite});
const vifViewSchema=openStruct({details:openStruct({
  vif_threshold:Schema.Finite,
  vif:Schema.Record(Schema.String,openStruct({value:nullableFinite,unavailable_reason:optionalString})),
})});
/** Faixa amostral e VIF por regressora, prontos para tabela; VIF indisponível traz o motivo. */
export function regressionCoherence(result:RegressionMethodResult){
  const vif=Option.getOrUndefined(Schema.decodeUnknownOption(vifViewSchema)(result.diagnostics.multicollinearity));
  return {
    vifThreshold:vif?.details.vif_threshold??null,
    regressors:Object.keys(result.coefficients).filter(key=>key!=='intercept').map(variable=>{
      const range=Option.getOrUndefined(Schema.decodeUnknownOption(rangeViewSchema)(result.sample_ranges[variable]));
      const reading=vif?.details.vif[variable];
      return {variable,minimum:range?.minimum??null,maximum:range?.maximum??null,vif:reading?.value??null,
        vifUnavailableReason:reading?.value==null?reading?.unavailable_reason??null:null};
    }),
  };
}
const diagnosticViewSchema=openStruct({status:Schema.optional(Schema.String)});
export function regressionPresentation(result:RegressionMethodResult){
  return {
    coefficients:Object.entries(result.coefficients).map(([key,estimate])=>({key,estimate,standardError:result.standard_errors[key]??null,pValue:result.p_values[key]??null})),
    observations:result.observations,
    projections:result.projections??[],
    diagnostics:Object.entries(result.diagnostics).map(([name,details])=>({
      name,details,status:Option.getOrUndefined(Schema.decodeUnknownOption(diagnosticViewSchema)(details))?.status,
    })),
  };
}
