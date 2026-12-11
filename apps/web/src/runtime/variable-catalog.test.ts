import { it, expect } from '#test';
import type { RuntimeDocument } from '@aimob/contracts';
import { applyPatch, newDocument, type DocumentPatch } from './document';
import {
  addInteraction,
  addVariable,
  baseCandidates,
  binaryCoding,
  categoriesOf,
  keyFromLabel,
  removeVariable,
  renameKey,
  searchCatalog,
  typologies,
} from './variable-catalog';

it('gera chave sem acento, espaço ou dígito inicial e evita repetição', () => {
  expect(keyFromLabel('Área de lazer', [])).toBe('area_de_lazer');
  expect(keyFromLabel('2º pavimento', [])).toBe('v_2_pavimento');
  expect(keyFromLabel('   ', [])).toBe('variavel');
  expect(keyFromLabel('Área', ['area', 'area_2'])).toBe('area_3');
});

it('adiciona variável já marcada para uso e não duplica a chave', () => {
  const document = newDocument();
  const patch = addVariable(document, { key: 'frente', label: 'Frente', unit: 'm', representation: 'quantitative' });
  expect(patch.independentVariables).toEqual(['area', 'frente']);
  expect(patch.transformations).toEqual({ area: 'identity', frente: 'identity' });
  expect(addVariable(document, { key: 'area', label: 'Área', unit: 'm²', representation: 'quantitative' })).toEqual({});
});

it('remove a variável do uso e da transformação', () => {
  const patch = removeVariable(newDocument(), 'area');
  expect(patch).toEqual({ variables: [], independentVariables: [], transformations: {} });
});

it('troca a chave levando os valores da amostra e dos avaliandos', () => {
  const document = newDocument(true);
  const patch = renameKey(document, 'area', 'area_total');
  expect(patch.independentVariables).toEqual(['area_total']);
  expect(patch.sample?.[0]?.values).toEqual({ area_total: 60, unit_price: 6000 });
  expect(patch.subjects?.[0]?.values).toEqual({ area_total: 72 });
  expect(renameKey(document, 'area', 'unit_price')).toEqual({});
});

it('busca no catálogo sem diferenciar acento', () => {
  const lotes = typologies.find(t => t.id === 'lotes')?.entries ?? [];
  expect(searchCatalog(lotes, 'area').map(item => item.key)).toContain('area');
  expect(new Set(lotes.map(item => item.key)).size).toBe(lotes.length);
});

const coded = (): RuntimeDocument => {
  const document = newDocument(true);
  const bairros = ['Centro', 'Savassi', 'Prado', 'Centro', 'Savassi', 'Prado'];
  return {
    ...document,
    variables: [...document.variables, { key: 'bairro', label: 'Bairro', unit: '', representation: 'text' }],
    sample: document.sample.map((item, index) => ({ ...item, textValues: { bairro: bairros[index] ?? '' } })),
    subjects: document.subjects.map(item => ({ ...item, textValues: { bairro: 'Savassi' } })),
    baseVariable: 'area',
  };
};
const apply = (document: RuntimeDocument, patch: DocumentPatch) => applyPatch(document, patch);

it('codificação binária: k categorias, k−1 dicotômicas e a referência declarada', () => {
  const document = coded();
  expect(categoriesOf(document, 'bairro')).toEqual(['Centro', 'Prado', 'Savassi']);
  const next = apply(document, binaryCoding(document, 'bairro', 'Prado'));
  expect(next.variables.filter(v => v.derivation).map(v => v.key)).toEqual(['bairro_centro', 'bairro_savassi']);
  expect(next.independentVariables).toEqual(['area', 'bairro_centro', 'bairro_savassi']);
  expect(next.groupings?.[0]).toMatchObject({ source: 'bairro', reference: 'Prado' });
  expect(binaryCoding(next, 'bairro', 'Prado')).toEqual({});
  expect(binaryCoding(document, 'bairro', 'Lourdes')).toEqual({});
  expect(binaryCoding(document, 'area', '60')).toEqual({});
});

it('renomear leva textos, derivações, agrupamentos e a base de Y junto', () => {
  let document = coded();
  document = apply(document, binaryCoding(document, 'bairro', 'Centro'));
  document = apply(document, addInteraction(document, 'area', 'bairro_prado'));
  document = apply(document, renameKey(document, 'bairro', 'regiao'));
  expect(document.sample[0]?.textValues).toEqual({ regiao: 'Centro' });
  expect(document.subjects[0]?.textValues).toEqual({ regiao: 'Savassi' });
  expect(document.variables.find(v => v.key === 'bairro_prado')?.derivation).toEqual({
    kind: 'indicator',
    source: 'regiao',
    category: 'Prado',
  });
  expect(document.groupings?.[0]?.source).toBe('regiao');

  document = apply(document, renameKey(document, 'area', 'area_privativa'));
  expect(document.baseVariable).toBe('area_privativa');
  expect(document.variables.find(v => v.derivation?.kind === 'product')?.derivation).toEqual({
    kind: 'product',
    factors: ['area_privativa', 'bairro_prado'],
  });
});

it('remover a origem leva as derivadas, desfaz o agrupamento e limpa a base', () => {
  let document = coded();
  document = apply(document, binaryCoding(document, 'bairro', 'Centro'));
  document = apply(document, addInteraction(document, 'area', 'bairro_prado'));
  const withoutBairro = apply(document, removeVariable(document, 'bairro'));
  expect(withoutBairro.variables.map(v => v.key)).toEqual(['area']);
  expect(withoutBairro.groupings).toEqual([]);
  const withoutArea = apply(document, removeVariable(document, 'area'));
  expect('baseVariable' in withoutArea).toBe(false);
  expect(withoutArea.variables.some(v => v.derivation?.kind === 'product')).toBe(false);
});

it('interação é declarada uma vez e só entre variáveis numéricas', () => {
  const document = coded();
  const next = apply(document, addInteraction(document, 'area', 'unit_price'));
  expect(next).toEqual(document);
  const withDummy = apply(document, binaryCoding(document, 'bairro', 'Centro'));
  const interacted = apply(withDummy, addInteraction(withDummy, 'area', 'bairro_prado'));
  const product = interacted.variables.at(-1);
  expect(product).toMatchObject({ representation: 'quantitative', label: 'Área × Bairro = Prado' });
  expect(addInteraction(interacted, 'bairro_prado', 'area')).toEqual({});
  expect(addInteraction(interacted, 'area', 'bairro')).toEqual({});
});

it('a base de Y nunca é escolhida por chave, rótulo ou unidade', () => {
  const document = newDocument(true);
  expect(baseCandidates(document).map(v => v.key)).toEqual(['area']);
  expect(document.baseVariable).toBeUndefined();
  expect(document.dependentCategory).toBeUndefined();
});

