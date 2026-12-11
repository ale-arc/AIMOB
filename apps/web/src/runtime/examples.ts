import type {RuntimeDocument} from '@aimob/contracts';
import terrenoReferencia from '../../../../test/fixtures/terreno-referencia.json';

/**
 * Modelo de referência de terreno urbano (34 dados, regressão com √(Valor total)).
 * O mesmo fixture é o oráculo do teste de paridade em `crates/aimob-core/tests`.
 */
export function terrenoReferenciaDocument():RuntimeDocument {
  const example=terrenoReferencia.document;
  return {
    ...example,
    baseDate:new Intl.DateTimeFormat('en-CA',{timeZone:'America/Sao_Paulo'}).format(new Date()),
    variables:example.variables.map(variable=>({...variable,representation:variable.representation as RuntimeDocument['variables'][number]['representation']})),
    dependent:{...example.dependent,representation:'quantitative'},
    subjects:example.subjects.map(subject=>({...subject,id:crypto.randomUUID()})),
    sample:example.sample.map(record=>({...record,values:{...record.values}})),
  };
}
