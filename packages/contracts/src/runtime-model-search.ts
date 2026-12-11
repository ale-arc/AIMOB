import {Schema} from 'effect';

/** Critérios que ordenam e recortam a mesa; R² ajustado e F só valem com uma escala de Y. */
export const modelSearchRankingCriteria=['aicc','adjusted_r_squared','f_statistic'] as const;
export type ModelSearchRankingCriterion=typeof modelSearchRankingCriteria[number];
/** Transformações candidatas de cada regressora sem declaração (padrão histórico do núcleo). */
export const defaultSearchTransforms=['identity','log','inverse','sqrt'] as const;

/** Busca declarada pelo avaliador no rascunho (#717); ausente, o núcleo usa os padrões históricos. */
export const runtimeModelSearchSchema=Schema.Struct({
  version:Schema.Literal(1),
  dependentTransformations:Schema.Array(Schema.String),
  transformsByVariable:Schema.Record(Schema.String,Schema.Array(Schema.String)),
  budget:Schema.Int,
  maximumVariables:Schema.Int,
  resultLimit:Schema.Int,
  rankingCriterion:Schema.Literals(modelSearchRankingCriteria),
});
export type RuntimeModelSearch=typeof runtimeModelSearchSchema.Type;

/** Modelo aplicado do candidato: escala de Y e regressoras com transformação, na ordem do candidato. */
export const runtimeCandidateModelSchema=Schema.Struct({
  dependentTransformation:Schema.String,
  variables:Schema.Array(Schema.Struct({key:Schema.String,transform:Schema.String})),
});
export type RuntimeCandidateModel=typeof runtimeCandidateModelSchema.Type;
/** Escolha de um candidato da busca selada: busca, selo, candidato, critério e justificativa. */
export const runtimeSearchSelectionSchema=Schema.Struct({
  executionId:Schema.String,resultHash:Schema.String,candidateHash:Schema.String,
  criterion:Schema.Struct({metric:Schema.String,value:Schema.Finite}),
  model:runtimeCandidateModelSchema,
  justification:Schema.optionalKey(Schema.String),
});
export type RuntimeSearchSelection=typeof runtimeSearchSelectionSchema.Type;

/** Modelo do rascunho no formato do candidato, para conferir se a escolha ainda vale. */
export function draftCandidateModel(document:{dependentTransformation:string;independentVariables:readonly string[];transformations:Readonly<Record<string,string>>}):RuntimeCandidateModel {
  return {
    dependentTransformation:document.dependentTransformation,
    variables:document.independentVariables.map(key=>({key,transform:document.transformations[key]??'identity'})),
  };
}

/** Vínculo com a busca só enquanto o modelo do rascunho for o candidato escolhido. */
export function withCoherentSearchSelection<D extends {dependentTransformation:string;independentVariables:readonly string[];transformations:Readonly<Record<string,string>>;searchSelection?:RuntimeSearchSelection}>(document:D):D {
  const selection=document.searchSelection;
  if(!selection||JSON.stringify(draftCandidateModel(document))===JSON.stringify(selection.model))return document;
  const rest={...document};
  delete rest.searchSelection;
  return rest;
}

/** Configuração inicial equivalente à busca histórica sobre as regressoras do modelo. */
export function defaultModelSearch(dependentTransformation:string,regressors:readonly string[]):RuntimeModelSearch {
  return {
    version:1,dependentTransformations:[dependentTransformation],
    transformsByVariable:Object.fromEntries(regressors.map(key=>[key,[...defaultSearchTransforms]])),
    budget:100,maximumVariables:Math.min(5,Math.max(1,regressors.length)),resultLimit:10,rankingCriterion:'aicc',
  };
}
