import {describe,expect,it} from 'bun:test';
import {Schema} from 'effect';
import vectors from '../../../protocols/method-execution/runtime-0.1.0/result-conformance.json';
import {regressionMethodResultSchema,modelSearchMethodResultSchema,factorsMethodResultSchema,regressionPresentation,SANITATION_CONTRACT} from '../src/method-results.js';
import {runtimeRetransformationSchema} from '../src/runtime-retransformation.js';
const schemas={regression:regressionMethodResultSchema,'model-search':modelSearchMethodResultSchema,factors:factorsMethodResultSchema};
const decode=(method:keyof typeof schemas,value:unknown)=>Schema.decodeUnknownSync(schemas[method])(value);
const regression=()=>structuredClone(vectors.cases.find(case_=>case_.method==='regression')!.result);
describe('Method result seam',()=>{
  it('keeps historical search bytes and decodes frozen effective configuration without using a draft',()=>{
    const wire=structuredClone(vectors.cases.find(case_=>case_.method==='model-search')!.result);
    const historical=decode('model-search',wire);
    expect(JSON.parse(JSON.stringify(historical))).toEqual(wire);
    const configuration={dependent_variable:'y',candidate_variables:['x'],transforms_by_variable:{x:['identity']},maximum_variables:1,result_limit:10,observation_count:5,expected_signs:{},scale_budgets:[{transform:'identity',budget:100}]};
    const current=Schema.decodeUnknownSync(modelSearchMethodResultSchema)({...wire,search_configuration:configuration});
    expect(current.search_configuration).toEqual(configuration);
    expect(()=>Schema.decodeUnknownSync(modelSearchMethodResultSchema)({...wire,search_configuration:{...configuration,result_limit:-1}})).toThrow();
  });
  it('reads previous result shapes without losing evidence or nulls',()=>{
    for(const case_ of vectors.cases){
      const decoded=decode(case_.method as keyof typeof schemas,case_.result);
      expect(JSON.parse(JSON.stringify(decoded))).toEqual(case_.result);
    }
  });
  it('refuses a result belonging to another method',()=>{
    for(const case_ of vectors.cases)for(const method of Object.keys(schemas) as (keyof typeof schemas)[])
      if(method!==case_.method)expect(()=>decode(method,case_.result)).toThrow();
  });
  it('refuses duplicate subject identities and interval absence without a reason',()=>{
    const duplicate=regression();
    duplicate.projections![1]!.subject_property_id=duplicate.projections![0]!.subject_property_id;
    expect(()=>decode('regression',duplicate)).toThrow();
    const malformed=regression();malformed.projections![0]!.confidence_interval=null;malformed.projections![0]!.interval_unavailable_reason=null;
    expect(()=>decode('regression',malformed)).toThrow();
  });
  it('types element examination and refuses suggestions or points without element_id',()=>{
    const hash='a'.repeat(64);
    const current=()=>{
      const wire:Record<string,unknown>=regression();
      const observations=wire.observations as {element_id:string;position:number;observed_original:number;fitted_original:number}[];
      const point=(row:typeof observations[number])=>({position:row.position,element_id:row.element_id});
      wire.sanitation_suggestions={sample_hash:hash,families:[{criterion:'studentized_residual',label:'Resíduo studentizado',threshold:2,status:'examined',
        suggestions:[{position:1,element_id:'E-1',statistic:2.5,threshold:2,automatic_exclusion:false}]}]};
      wire.diagnostic_plots={
        residual_vs_fitted:observations.map(row=>({...point(row),fitted:1,residual:0,studentized_internal:0})),
        studentized_band:{low:-2,high:2},
        normal_qq:observations.map(row=>({...point(row),theoretical_quantile:0,sample_quantile:0})),normal_qq_unavailable_reason:null,
        adherence:observations.map(row=>({...point(row),observed:row.observed_original,estimated:row.fitted_original})),
        adherence_axes:{abscissa:'observed',ordinate:'estimated'},
        ordered_residuals:observations.map((row,index)=>({...point(row),order:index+1,fitted:1,residual:0})),
      };
      return wire as {sanitation_suggestions:{families:{suggestions?:{element_id?:string}[];status:string;reason?:string;not_examined?:unknown[]}[]};diagnostic_plots:{adherence:{element_id?:string}[]}};
    };
    expect(()=>decode('regression',current())).not.toThrow();
    const anonymous=current();delete anonymous.sanitation_suggestions.families[0]!.suggestions![0]!.element_id;
    expect(()=>decode('regression',anonymous)).toThrow();
    const unnamedPoint=current();delete unnamedPoint.diagnostic_plots.adherence[0]!.element_id;
    expect(()=>decode('regression',unnamedPoint)).toThrow();
    const silent=current();silent.sanitation_suggestions.families[0]={...silent.sanitation_suggestions.families[0]!,status:'not_examinable',suggestions:[]};
    expect(()=>decode('regression',silent)).toThrow();
    const generic=regression() as Record<string,unknown>;generic.sanitation_suggestions={anything:true};
    expect(()=>decode('regression',generic)).toThrow();
    const anonymousRow=regression() as {observations:{element_id?:string}[]};delete anonymousRow.observations[0]!.element_id;
    expect(()=>decode('regression',anonymousRow)).toThrow();
  });
  it('ties the sanitation operator to its sealed contract and still reads families without it',()=>{
    const family={criterion:'studentized_residual',label:'Resíduo studentizado',threshold:2,status:'examined',suggestions:[]};
    const withBlock=(block:object)=>({...regression(),sanitation_suggestions:{sample_hash:'a'.repeat(64),...block}});
    const operator={operator:'>=',absolute:true};
    expect(()=>decode('regression',withBlock({contract:SANITATION_CONTRACT,families:[{...family,...operator}]}))).not.toThrow();
    expect(()=>decode('regression',withBlock({families:[family]}))).not.toThrow();
    expect(()=>decode('regression',withBlock({contract:SANITATION_CONTRACT,families:[family]}))).toThrow();
    expect(()=>decode('regression',withBlock({families:[{...family,...operator}]}))).toThrow();
    expect(()=>decode('regression',withBlock({contract:SANITATION_CONTRACT,families:[{...family,...operator,operator:'~'}]}))).toThrow();
    expect(()=>decode('regression',withBlock({contract:SANITATION_CONTRACT,families:[{...family,...operator,absolute:false}]}))).toThrow();
    expect(()=>decode('regression',withBlock({contract:{...SANITATION_CONTRACT,sha256:'b'.repeat(64)},families:[{...family,...operator}]}))).toThrow();
  });
  it('decodes the complementary diagnostics and refuses missing or unexplained fields',()=>{
    const block={
      normality_bands:{available:true,unavailable_reason:null,total:5,bands:[
        {limit:1,count:4,observed_percent:80,theoretical_percent:68},
        {limit:1.64,count:5,observed_percent:100,theoretical_percent:90},
        {limit:1.96,count:5,observed_percent:100,theoretical_percent:95}]},
      correlations:{scale:'transformed',variables:['y','x'],isolated:{y:{y:1,x:0.77},x:{y:0.77,x:1}},
        high_threshold:0.8,high_pairs:[],partial_unavailable_reason:null},
      estimate_scale_fit:{available:true,unavailable_reason:null,r_squared:0.6,correlation:0.77,standard_deviation:0.89,degrees_of_freedom:3},
    };
    const decoded=decode('regression',{...regression(),complementary_diagnostics:block});
    expect(decoded.complementary_diagnostics?.normality_bands.bands[0]!.count).toBe(4);
    const without=(path:'normality_bands'|'correlations'|'estimate_scale_fit',key:string)=>{
      const copy=structuredClone(block) as Record<string,Record<string,unknown>>;delete copy[path]![key];return copy;
    };
    for(const [path,key] of [['normality_bands','bands'],['correlations','isolated'],['estimate_scale_fit','standard_deviation']] as const)
      expect(()=>decode('regression',{...regression(),complementary_diagnostics:without(path,key)})).toThrow();
    const silent=structuredClone(block);silent.normality_bands.available=false;
    expect(()=>decode('regression',{...regression(),complementary_diagnostics:silent})).toThrow();
    const counted=structuredClone(block);(counted.normality_bands.bands[0] as {count:number|null}).count=null;
    expect(()=>decode('regression',{...regression(),complementary_diagnostics:counted})).toThrow();
  });
  it('keeps legitimate interval absence and builds a typed presentation',()=>{
    const wire=regression();wire.projections![0]!.confidence_interval=null;wire.projections![0]!.interval_unavailable_reason='Intervalo cruza domínio inválido.';
    const result=Schema.decodeUnknownSync(regressionMethodResultSchema)(wire);
    const view=regressionPresentation(result);
    expect(view.projections[0]!.confidence_interval).toBeNull();
    expect(view.coefficients.find(coefficient=>coefficient.key==='x')!.estimate).toBe(0.6);
    expect(view.observations[0]!.fitted_original).toBe(2.8);
  });
  it('refuses complementary diagnostics without their frozen contract or with a forged one',()=>{
    const stray=regression() as Record<string,unknown>&{diagnostics:Record<string,unknown>};
    stray.diagnostics={...stray.diagnostics,homoscedasticity:{details:{tests:{white:{method:'white_lm'}}}}};
    expect(()=>decode('regression',stray)).toThrow();
    const producer={...regression(),engine_version:'2.9.0'};
    expect(()=>decode('regression',producer)).toThrow();
    const forged={...regression(),diagnostics_contract:{version:'1.0.0',sha256:'f'.repeat(64)}};
    expect(()=>decode('regression',forged)).toThrow();
  });
  it('refuses a lognormal region without its contract and a 2.10 producer without the numerical contract',()=>{
    const stray=regression() as Record<string,unknown>&{projections:Record<string,unknown>[]};
    stray.projections[0]!.lognormal_mean_interval={};
    expect(()=>decode('regression',stray)).toThrow();
    expect(()=>decode('regression',{...regression(),engine_version:'2.10.0'})).toThrow();
    const leaf={...regression(),lognormal_interval_contract:{version:'1.0.0',sha256:'5e2f16ef654e73fae5b199dfdf1b018dc83c047bbc702bc5444c42be901ed3f3'}};
    expect(()=>decode('regression',leaf)).toThrow();
  });
  it('decodes a Duan smearing only under its contract and without a classical interval',()=>{
    const contract=(version:string)=>({version,sha256:'a'.repeat(64)});
    const smearing=(version:string,interval:unknown=null)=>{
      const wire=regression() as Record<string,unknown>&{projections:Record<string,unknown>[]};
      const projections=wire.projections.map(projection=>({...projection,confidence_interval:interval,interval_unavailable_reason:'IC da média por smearing indisponível.'}));
      return {...wire,dependent_transformation:'sqrt',retransformation_method:'smearing',numerical_contract:contract('1.0.0'),retransformation_contract:contract(version),projection:null,projections};
    };
    expect(decode('regression',smearing('1.1.0')).retransformation_method).toBe('smearing');
    expect(()=>decode('regression',smearing('1.0.0'))).toThrow();
    expect(()=>decode('regression',smearing('1.1.0',{low:1,high:2}))).toThrow();
  });
  it('asks the smearing only for the constant variance',()=>{
    const accepts=Schema.is(runtimeRetransformationSchema);
    const variance='Resíduos sem tendência com o valor ajustado.';
    const normal='Resíduos examinados no gráfico normal.';
    expect(accepts({method:'smearing',assumptions:{constantVarianceJustification:variance}})).toBe(true);
    expect(accepts({method:'smearing'})).toBe(false);
    expect(accepts({method:'smearing',assumptions:{constantVarianceJustification:'curta'}})).toBe(false);
    expect(accepts({method:'smearing',assumptions:{constantVarianceJustification:variance,normalErrorJustification:normal}})).toBe(false);
    expect(accepts({method:'lognormal_mean',assumptions:{constantVarianceJustification:variance}})).toBe(false);
    expect(accepts({method:'lognormal_mean',assumptions:{constantVarianceJustification:variance,normalErrorJustification:normal}})).toBe(true);
  });
});

describe('contrato da mesa completa da busca',()=>{
  const {result}=vectors.cases.find(case_=>case_.method==='model-search')!;
  const sha256='a'.repeat(64);
  const intercept={coefficient:3,sign_not_applicable_reason:'O intercepto não multiplica regressora.'};
  const table=(version:string,engine_version:string,patch:Record<string,unknown>)=>()=>Schema.decodeUnknownSync(modelSearchMethodResultSchema)({
    ...result,engine_version,table_contract:{version,sha256},
    candidates:(result as {candidates:Record<string,unknown>[]}).candidates.map(candidate=>({...candidate,...patch})),
  });
  it('1.1.0 exige o intercepto com o motivo de não ter sinal',()=>{
    expect(table('1.1.0','2.13.0',{intercept})).not.toThrow();
    expect(table('1.1.0','2.13.0',{})).toThrow();
    expect(table('1.1.0','2.13.0',{intercept:{...intercept,sign_not_applicable_reason:' '}})).toThrow();
  });
  it('1.0.0 segue legível, sem o intercepto e com o produtor dele',()=>{
    expect(table('1.0.0','2.12.0',{})).not.toThrow();
    expect(table('1.0.0','2.12.0',{intercept})).toThrow();
    expect(table('1.0.0','2.13.0',{})).toThrow();
  });
});
