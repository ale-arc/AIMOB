import {usePanelDraft} from './panel-drafts';
import type {ModelSearchMethodResult} from '@aimob/contracts';
import {runtimeTransformLabel as label} from './transform-labels';
import {formatNumeric,formatOrReason} from './numeric-format';

type Candidate=ModelSearchMethodResult['candidates'][number];
type Props={result:ModelSearchMethodResult;revision:number;executionId:string;editable:boolean;onSelect:(candidate:Candidate,reason:string)=>void};
/** Métricas de ordenação publicadas pelo motor; ΔAICc e pesos continuam sobre o AICc. */
const rankingMetrics:Record<string,{label:string;order:string}|undefined>={
  aicc:{label:'AICc na escala transformada de Y',order:'do menor para o maior'},
  aicc_original_scale:{label:'AICc na escala original de Y',order:'do menor para o maior'},
  adjusted_r_squared:{label:'R² ajustado',order:'do maior para o menor'},
  f_statistic:{label:'F',order:'do maior para o menor'},
};
/** Faixas de ΔAICc publicadas pelo motor; o rótulo descreve suporte relativo, não grau normativo. */
const evidenceLabels:Record<string,string|undefined>={reference:'Referência',competitive:'Competitivo (ΔAICc ≤ 2)',limited:'Suporte limitado (ΔAICc ≤ 7)',weak:'Suporte fraco (ΔAICc > 7)'};
const signLabels:Record<string,string>={positive:'positivo',negative:'negativo',zero:'nulo'};

type SignReading=NonNullable<Candidate['original_scale_signs']>[string];
const signText=(reading:SignReading)=>reading.sign
  ?`${signLabels[reading.sign]}${reading.contrary_to_expected?' · contrário ao declarado':''}`
  :`indeterminado: ${reading.unavailable_reason}`;

/** Coeficientes, sinal na escala original e projeção do avaliando de um candidato da mesa completa. */
function CandidateDetail({candidate}:{candidate:Candidate}) {
  const {intercept,original_scale_signs:signs}=candidate;const projections=candidate.projections??[];
  return <details><summary>Coeficientes e projeção</summary>
    <table><thead><tr><th scope="col">Termo</th><th scope="col">Coeficiente</th><th scope="col">Sinal na escala original</th></tr></thead><tbody>
      {intercept&&<tr><th scope="row" className="runtime-row-header">Intercepto</th><td>{formatNumeric(intercept.coefficient,4)}</td>
        <td>não se aplica: {intercept.sign_not_applicable_reason}</td></tr>}
      {Object.entries(candidate.coefficients).map(([key,value])=>{const reading=signs?.[key];return <tr key={key}>
        <th scope="row" className="runtime-row-header">{key}</th><td>{formatNumeric(value,4)}</td>
        <td>{reading?signText(reading):'não lido: a busca é anterior ao contrato da mesa completa'}</td>
      </tr>;})}
    </tbody></table>
    {projections.length>0&&<ul aria-label="Projeção por avaliando">{projections.map((projection,index)=><li key={projection.subject_property_id??index}>
      {projection.designation??projection.subject_property_id??`Avaliando ${index+1}`}: {projection.point_estimate===null
        ?`indisponível (${'unavailable_reason' in projection?projection.unavailable_reason:''})`
        :`${formatNumeric(projection.point_estimate,4)}${projection.confidence_interval?` · IC ${formatNumeric(projection.confidence_interval.low,4)} a ${formatNumeric(projection.confidence_interval.high,4)}`:` · IC indisponível: ${projection.interval_unavailable_reason??''}`}`}
    </li>)}</ul>}
  </details>;
}

export function ModelSearchPanel({result,revision,executionId,editable,onSelect}:Props) {
  const [reason,setReason,clearReason]=usePanelDraft(`candidate:${executionId}`,()=>'');const config=result.search_configuration;
  const corrected=result.ranking_metric==='aicc_original_scale';const metric=rankingMetrics[result.ranking_metric];const knownMetric=metric!==undefined;
  const originalScaleReason=result.unavailable_reasons?.['candidates.aicc_original_scale'];
  const criterion=metric?.label??'AICc na escala transformada de Y';
  const counters=[['Combinações possíveis',result.total_candidates],['Examinadas',result.evaluated_candidates],['Aceitas para comparação',result.accepted_candidates],['Orçamento',result.budget],['Descartadas por domínio',result.skipped_invalid_domain],['Singularidade ou cálculo indisponível',result.skipped_singular],['Recusadas por sinal',result.rejected_by_sign]] as const;
  return <section aria-label="Cobertura e candidatos da busca">
    <h3>{result.truncated?'Busca incompleta':'Busca completa no espaço configurado'}</h3>
    {result.truncated&&<p role="alert" className="runtime-notice">Busca parcial: foram examinadas {result.evaluated_candidates.toLocaleString('pt-BR')} de {result.total_candidates.toLocaleString('pt-BR')} combinações possíveis. A ordem da mesa vale para o subconjunto examinado; não comprova o melhor modelo em todo o espaço configurado.</p>}
    <p>Dados congelados da execução {executionId} · revisão {revision} · motor {result.engine_version}.</p>
    <dl className="runtime-search-counts">{counters.map(([name,value])=><div key={name}><dt>{name}</dt><dd>{value.toLocaleString('pt-BR')}</dd></div>)}</dl>
    <p>Examinadas inclui combinações aceitas e descartadas; cada tentativa consome o orçamento, inclusive quando o domínio é inválido. O grupo de singularidade também inclui insuficiência de graus de liberdade e cálculo numérico indisponível. Aceita para comparação não significa aprovação normativa.</p>
    {config?<details><summary>Configuração efetiva desta execução</summary><dl>
      <dt>Variável dependente</dt><dd>{config.dependent_variable}</dd>
      <dt>Escalas de Y e orçamento por escala</dt><dd>{config.scale_budgets.map((scale,index)=><div key={index}>{label(scale.transform)}: {scale.budget.toLocaleString('pt-BR')} tentativas</div>)}</dd>
      <dt>Variáveis candidatas, na ordem declarada</dt><dd>{config.candidate_variables.join(', ')}</dd>
      <dt>Transformações por variável</dt><dd>{Object.entries(config.transforms_by_variable).map(([key,transforms])=><div key={key}>{key}: {transforms.map(label).join(', ')}</div>)}</dd>
      <dt>Máximo de regressoras por modelo</dt><dd>{config.maximum_variables}</dd>
      <dt>Limite de candidatos na mesa</dt><dd>{config.result_limit}</dd>
      <dt>Observações usadas</dt><dd>{config.observation_count}</dd>
      <dt>Sinais esperados</dt><dd>{Object.entries(config.expected_signs).map(([key,sign])=>`${key}: ${sign==='positive'?'positivo':sign==='negative'?'negativo':sign}`).join('; ')||'Nenhum filtro de sinal declarado'}</dd>
    </dl></details>:<p className="runtime-notice">Configuração efetiva não registrada neste resultado histórico. Os contadores acima são os publicados pela execução; a configuração do rascunho atual não preenche essa ausência.</p>}
    <p>{knownMetric?`Ordenação por ${criterion}, ${metric.order}, entre as combinações aceitas e examinadas.`:`Critério de ordenação publicado: ${result.ranking_metric}. Esta interface não reconhece sua semântica e mantém os campos originais.`} AICc, F e R² ajustado são apoio estatístico à escolha profissional; não atribuem grau normativo.</p>
    {originalScaleReason&&<p>AICc na escala original indisponível: {originalScaleReason}</p>}
    {result.truncated&&<label>Justificativa da escolha na busca parcial<textarea aria-label="Justificativa da escolha na busca parcial" disabled={!editable} value={reason} onChange={event=>setReason(event.target.value)} /><small>A limitação da cobertura e esta justificativa acompanharão a confirmação da nova revisão. O vínculo definitivo da seleção à busca pertence ao fluxo de seleção profissional.</small></label>}
    {result.accepted_candidates===0&&<p>Nenhuma combinação foi aceita para comparação. Confira os motivos de descarte e a configuração congelada.</p>}
    {result.candidates.length>0&&<div className="runtime-table-wrap"><table><thead><tr><th scope="col">Modelo e escala de Y</th><th scope="col">{rankingMetrics[corrected?'aicc_original_scale':'aicc']!.label}</th><th scope="col">ΔAICc</th><th scope="col">Peso de Akaike</th><th scope="col">Evidência relativa</th><th scope="col">F — apoio estatístico</th><th scope="col">R² ajustado — apoio estatístico</th><th scope="col">Maior p das regressoras</th><th scope="col">p do modelo</th><th scope="col">Coeficientes e projeção</th><th scope="col">Escolha profissional</th></tr></thead><tbody>{result.candidates.map(candidate=><tr key={candidate.candidate_hash}>
      <th scope="row" className="runtime-row-header">{candidate.variables.map(variable=>`${label(variable.transform)}(${variable.key})`).join(' + ')} · Y: {label(candidate.dependent_transform)}</th>
      <td>{corrected?formatOrReason(candidate.aicc_original_scale,originalScaleReason??'AICc na escala original não publicado pelo motor',4):formatNumeric(candidate.aicc,4)}</td><td>{formatNumeric(candidate.delta_aicc,4)}</td><td>{formatNumeric(candidate.akaike_weight,4)}</td>
      <td>{evidenceLabels[candidate.evidence_classification]??candidate.evidence_classification}</td>
      <td>{formatNumeric(candidate.f_statistic,4)}</td><td>{formatNumeric(candidate.adjusted_r_squared,4)}</td>
      <td>{formatNumeric(candidate.maximum_regressor_p_value,4)}</td><td>{formatNumeric(candidate.model_p_value,4)}</td>
      <td><CandidateDetail candidate={candidate}/></td>
      <td><button disabled={!editable||!knownMetric||(result.truncated&&!reason.trim())} onClick={()=>{onSelect(candidate,reason);clearReason();}}>Selecionar candidato</button></td>
    </tr>)}</tbody></table></div>}
  </section>;
}
