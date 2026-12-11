import type { RuntimeDocument } from '@aimob/contracts';
import type { DocumentPatch } from './document';

export type RuntimeVariable = RuntimeDocument['dependent'];
export type Representation = RuntimeVariable['representation'];

export type CatalogGroup = 'Terreno e área' | 'Construção' | 'Localização' | 'Mercado';

export type CatalogEntry = {
  key: string;
  label: string;
  unit: string;
  representation: Representation;
  group: CatalogGroup;
  hint: string;
};

export type Typology = { id: string; label: string; entries: CatalogEntry[] };

export const representationLabel: Record<Representation, string> = {
  quantitative: 'Quantitativa',
  dichotomous: 'Dicotômica 0/1',
  proxy: 'Proxy',
  allocated_code: 'Código alocado',
  adjusted_code: 'Código ajustado',
  text: 'Texto (identificação)',
};

export const catalogGroups: CatalogGroup[] = [
  'Terreno e área',
  'Construção',
  'Localização',
  'Mercado',
];

const entry = (
  key: string,
  label: string,
  unit: string,
  representation: Representation,
  group: CatalogGroup,
  hint: string,
): CatalogEntry => ({ key, label, unit, representation, group, hint });

const market = [
  entry('evento', 'Natureza do evento', '', 'dichotomous', 'Mercado', '1 = oferta, 0 = transação'),
  entry('data_coleta', 'Data da coleta', 'meses', 'quantitative', 'Mercado', 'Meses desde a data-base'),
];

const location = [
  entry('localizacao', 'Localização', '', 'allocated_code', 'Localização', 'Classe de localização'),
  entry('indice_fiscal', 'Índice fiscal', 'R$/m²', 'proxy', 'Localização', 'Valor venal de referência'),
  entry('bairro', 'Bairro', '', 'allocated_code', 'Localização', 'Código por bairro'),
  entry('distancia_polo', 'Distância ao polo', 'm', 'quantitative', 'Localização', 'Até o polo valorizante'),
];

const building = [
  entry('padrao', 'Padrão construtivo', '', 'allocated_code', 'Construção', 'Baixo, normal, alto'),
  entry('conservacao', 'Estado de conservação', '', 'allocated_code', 'Construção', 'Escala de conservação'),
  entry('idade', 'Idade aparente', 'anos', 'quantitative', 'Construção', 'Anos de uso aparente'),
  entry('vagas', 'Vagas de garagem', 'un', 'quantitative', 'Construção', 'Quantidade de vagas'),
];

export const typologies: Typology[] = [
  {
    id: 'lotes',
    label: 'Lotes',
    entries: [
      entry('area', 'Área total', 'm²', 'quantitative', 'Terreno e área', 'Área do lote'),
      entry('frente', 'Frente', 'm', 'quantitative', 'Terreno e área', 'Testada principal'),
      entry('profundidade', 'Profundidade', 'm', 'quantitative', 'Terreno e área', 'Profundidade equivalente'),
      entry('esquina', 'Esquina', '', 'dichotomous', 'Terreno e área', '1 = lote de esquina'),
      entry('topografia', 'Topografia', '', 'allocated_code', 'Terreno e área', 'Plano, aclive, declive'),
      entry('coef_aproveitamento', 'Coeficiente de aproveitamento', '', 'quantitative', 'Terreno e área', 'Potencial construtivo'),
      entry('pavimentacao', 'Pavimentação', '', 'dichotomous', 'Localização', '1 = via pavimentada'),
      ...location,
      ...market,
    ],
  },
  {
    id: 'apartamentos',
    label: 'Apartamentos',
    entries: [
      entry('area_privativa', 'Área privativa', 'm²', 'quantitative', 'Terreno e área', 'Área privativa da unidade'),
      entry('dormitorios', 'Dormitórios', 'un', 'quantitative', 'Construção', 'Quantidade de quartos'),
      entry('suites', 'Suítes', 'un', 'quantitative', 'Construção', 'Quantidade de suítes'),
      ...building,
      entry('andar', 'Andar', 'pav', 'quantitative', 'Construção', 'Pavimento da unidade'),
      entry('elevador', 'Elevador', '', 'dichotomous', 'Construção', '1 = possui elevador'),
      entry('lazer', 'Área de lazer', '', 'dichotomous', 'Construção', '1 = condomínio com lazer'),
      ...location,
      ...market,
    ],
  },
  {
    id: 'casas',
    label: 'Casas',
    entries: [
      entry('area_construida', 'Área construída', 'm²', 'quantitative', 'Terreno e área', 'Área edificada'),
      entry('area_terreno', 'Área do terreno', 'm²', 'quantitative', 'Terreno e área', 'Área do lote'),
      entry('dormitorios', 'Dormitórios', 'un', 'quantitative', 'Construção', 'Quantidade de quartos'),
      entry('suites', 'Suítes', 'un', 'quantitative', 'Construção', 'Quantidade de suítes'),
      ...building,
      entry('piscina', 'Piscina', '', 'dichotomous', 'Construção', '1 = possui piscina'),
      ...location,
      ...market,
    ],
  },
  {
    id: 'salas',
    label: 'Salas e lojas',
    entries: [
      entry('area_privativa', 'Área privativa', 'm²', 'quantitative', 'Terreno e área', 'Área privativa da unidade'),
      ...building,
      entry('andar', 'Andar', 'pav', 'quantitative', 'Construção', 'Pavimento da unidade'),
      entry('terreo', 'Térreo com frente para a via', '', 'dichotomous', 'Localização', '1 = loja de rua'),
      ...location,
      ...market,
    ],
  },
  {
    id: 'galpoes',
    label: 'Galpões',
    entries: [
      entry('area_construida', 'Área construída', 'm²', 'quantitative', 'Terreno e área', 'Área edificada'),
      entry('area_terreno', 'Área do terreno', 'm²', 'quantitative', 'Terreno e área', 'Área do lote'),
      entry('pe_direito', 'Pé-direito', 'm', 'quantitative', 'Construção', 'Altura livre'),
      entry('docas', 'Docas', 'un', 'quantitative', 'Construção', 'Quantidade de docas'),
      entry('padrao', 'Padrão construtivo', '', 'allocated_code', 'Construção', 'Baixo, normal, alto'),
      entry('idade', 'Idade aparente', 'anos', 'quantitative', 'Construção', 'Anos de uso aparente'),
      entry('acesso_rodovia', 'Acesso a rodovia', '', 'dichotomous', 'Localização', '1 = acesso direto'),
      ...location,
      ...market,
    ],
  },
];

export const dependentPresets: RuntimeVariable[] = [
  { key: 'unit_price', label: 'Valor unitário', unit: 'R$/m²', representation: 'quantitative' },
  { key: 'total_price', label: 'Valor total', unit: 'R$', representation: 'quantitative' },
];

/** Gera uma chave estável e única a partir do nome, sem acentos nem espaços. */
export function keyFromLabel(label: string, taken: Iterable<string>): string {
  const base =
    label
      .normalize('NFD')
      .replace(/[̀-ͯ]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '_')
      .replace(/^_+|_+$/g, '')
      .replace(/^(\d)/, 'v_$1') || 'variavel';
  const used = new Set(taken);
  if (!used.has(base)) return base;
  let suffix = 2;
  while (used.has(`${base}_${suffix}`)) suffix++;
  return `${base}_${suffix}`;
}

export function variableFromEntry(item: CatalogEntry): RuntimeVariable {
  return { key: item.key, label: item.label, unit: item.unit, representation: item.representation };
}

type VariablesSlice = Pick<RuntimeDocument, 'variables' | 'independentVariables' | 'transformations'>;
type Patch = DocumentPatch;
type Derivation = NonNullable<RuntimeVariable['derivation']>;
export type Grouping = NonNullable<RuntimeDocument['groupings']>[number];
export type ExpectedSign = NonNullable<RuntimeVariable['expectedSign']>;

/** Acrescenta a variável ao documento e já a marca para uso no modelo (texto nunca entra no modelo). */
export function addVariable(document: VariablesSlice, variable: RuntimeVariable): Patch {
  if (document.variables.some(v => v.key === variable.key)) return {};
  if (variable.representation === 'text') return { variables: [...document.variables, variable] };
  return {
    variables: [...document.variables, variable],
    independentVariables: [...document.independentVariables, variable.key],
    transformations: { ...document.transformations, [variable.key]: 'identity' },
  };
}

const derivationSources = (derivation: Derivation | undefined): string[] =>
  !derivation ? [] : derivation.kind === 'indicator' ? [derivation.source] : derivation.factors;

/** A chave e todas as derivadas que dependem dela, direta ou indiretamente. */
function withDependents(variables: RuntimeVariable[], key: string): Set<string> {
  const removed = new Set([key]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const v of variables)
      if (!removed.has(v.key) && derivationSources(v.derivation).some(s => removed.has(s))) {
        removed.add(v.key);
        grew = true;
      }
  }
  return removed;
}

/**
 * Remove a variável e as derivadas que dependem dela, tirando-as dos agrupamentos e da base de Y.
 * Os campos opcionais só entram no patch quando o documento já os tem.
 */
export function removeVariable(
  document: VariablesSlice & Partial<Pick<RuntimeDocument, 'groupings' | 'baseVariable'>>,
  key: string,
): Patch {
  const removed = withDependents(document.variables, key);
  const patch: Patch = {
    variables: document.variables.filter(v => !removed.has(v.key)),
    independentVariables: document.independentVariables.filter(k => !removed.has(k)),
    transformations: Object.fromEntries(
      Object.entries(document.transformations).filter(([k]) => !removed.has(k)),
    ),
  };
  if (document.groupings)
    patch.groupings = document.groupings
      .map(g => ({ ...g, members: g.members.filter(m => !removed.has(m)) }))
      .filter(g => g.members.length > 0 && !(g.source && removed.has(g.source)));
  if (document.baseVariable && removed.has(document.baseVariable)) patch.baseVariable = undefined;
  return patch;
}

/** Move a entrada `from` para `to`; sem `from`, o registro fica como está. */
const renameEntry = <T,>(record: Record<string, T>, from: string, to: string) =>
  from in record
    ? Object.fromEntries(
        Object.entries(record)
          .filter(([key]) => key !== to)
          .map(([key, value]) => [key === from ? to : key, value]),
      )
    : record;

type ValuesSlice = Pick<RuntimeDocument, 'sample' | 'subjects'>;

function moveRecord<T extends { values: Record<string, number>; textValues?: Record<string, string> }>(
  item: T,
  from: string,
  to: string,
): T {
  const next = { ...item, values: renameEntry(item.values, from, to) };
  if (item.textValues) next.textValues = renameEntry(item.textValues, from, to);
  return next;
}

/** Leva os valores lançados (números e textos) na amostra e nos avaliandos de uma chave para outra. */
function moveValues(document: ValuesSlice, from: string, to: string): Required<Pick<RuntimeDocument, 'sample' | 'subjects'>> {
  return {
    sample: document.sample.map(item => moveRecord(item, from, to)),
    subjects: document.subjects.map(item => moveRecord(item, from, to)),
  };
}

const swap = (key: string, from: string, to: string) => (key === from ? to : key);

function renameDerivation(derivation: Derivation, from: string, to: string): Derivation {
  return derivation.kind === 'indicator'
    ? { ...derivation, source: swap(derivation.source, from, to) }
    : { ...derivation, factors: derivation.factors.map(k => swap(k, from, to)) };
}

/**
 * Troca a chave de uma variável levando junto a escolha de uso, a transformação, os valores
 * lançados, as derivações, os agrupamentos e a base de Y. Chave repetida é recusada.
 */
export function renameKey(document: RuntimeDocument, from: string, to: string): Patch {
  const taken = [document.dependent.key, ...document.variables.map(v => v.key)];
  if (from === to || !to || taken.includes(to)) return {};
  const patch: Patch = {
    variables: document.variables.map(v => {
      const next = v.key === from ? { ...v, key: to } : v;
      return next.derivation ? { ...next, derivation: renameDerivation(next.derivation, from, to) } : next;
    }),
    independentVariables: document.independentVariables.map(k => swap(k, from, to)),
    transformations: renameEntry(document.transformations, from, to),
    ...moveValues(document, from, to),
  };
  if (document.groupings)
    patch.groupings = document.groupings.map(g => {
      const next = { ...g, members: g.members.map(m => swap(m, from, to)) };
      if (g.source) next.source = swap(g.source, from, to);
      return next;
    });
  if (document.baseVariable === from) patch.baseVariable = to;
  return patch;
}

/** Variáveis que o avaliador pode declarar como base de Y: quantitativas e lançadas. */
export function baseCandidates(document: Pick<RuntimeDocument, 'variables'>): RuntimeVariable[] {
  return document.variables.filter(v => v.representation === 'quantitative' && !v.derivation);
}

/** Categorias observadas de uma variável de texto ou de código, em ordem estável. */
export function categoriesOf(document: RuntimeDocument, key: string): string[] {
  const variable = document.variables.find(v => v.key === key);
  if (!variable) return [];
  const records = [...document.sample, ...document.subjects];
  if (variable.representation === 'text') {
    const found = new Set(records.map(r => r.textValues?.[key]?.trim() ?? '').filter(Boolean));
    return [...found].sort((a, b) => a.localeCompare(b, 'pt-BR'));
  }
  const found = new Set(records.flatMap(r => (key in r.values ? [r.values[key] as number] : [])));
  return [...found].sort((a, b) => a - b).map(String);
}

/** Variáveis de origem possíveis para a codificação binária. */
export function codingSources(document: Pick<RuntimeDocument, 'variables'>): RuntimeVariable[] {
  return document.variables.filter(
    v => !v.derivation && ['text', 'allocated_code', 'adjusted_code'].includes(v.representation),
  );
}

/**
 * Codificação binária: k categorias viram k−1 dicotômicas derivadas, com a categoria de
 * referência declarada, registradas como um agrupamento. Os valores são derivados no núcleo.
 */
export function binaryCoding(document: RuntimeDocument, sourceKey: string, reference: string): Patch {
  const source = codingSources(document).find(v => v.key === sourceKey);
  const categories = categoriesOf(document, sourceKey);
  const groupings = document.groupings ?? [];
  if (!source || categories.length < 2 || !categories.includes(reference)) return {};
  if (groupings.some(g => g.source === sourceKey)) return {};
  const taken = [document.dependent.key, ...document.variables.map(v => v.key)];
  const dummies = categories
    .filter(category => category !== reference)
    .map((category): RuntimeVariable => {
      const key = keyFromLabel(`${source.key} ${category}`, taken);
      taken.push(key);
      return {
        key,
        label: `${source.label} = ${category}`,
        unit: '',
        representation: 'dichotomous',
        derivation: { kind: 'indicator', source: source.key, category },
      };
    });
  return {
    variables: [...document.variables, ...dummies],
    independentVariables: [...document.independentVariables, ...dummies.map(v => v.key)],
    transformations: {
      ...document.transformations,
      ...Object.fromEntries(dummies.map(v => [v.key, 'identity'])),
    },
    groupings: [
      ...groupings,
      {
        key: keyFromLabel(source.key, groupings.map(g => g.key)),
        label: source.label,
        source: source.key,
        reference,
        members: dummies.map(v => v.key),
      },
    ],
  };
}

/** Agrupamento declarado à mão: dicotômicas de uma mesma característica, cada uma em um só. */
export function addGrouping(document: RuntimeDocument, label: string, members: string[]): Patch {
  const groupings = document.groupings ?? [];
  const grouped = new Set(groupings.flatMap(g => g.members));
  const valid = members.filter(
    m => !grouped.has(m) && document.variables.some(v => v.key === m && v.representation === 'dichotomous'),
  );
  if (!label.trim() || valid.length === 0) return {};
  return {
    groupings: [
      ...groupings,
      { key: keyFromLabel(label, groupings.map(g => g.key)), label: label.trim(), members: valid },
    ],
  };
}

export function removeGrouping(document: RuntimeDocument, key: string): Patch {
  return { groupings: (document.groupings ?? []).filter(g => g.key !== key) };
}

/** Quantos agrupamentos têm ao menos uma dicotômica no modelo. */
export function groupingsInModel(document: RuntimeDocument): number {
  return (document.groupings ?? []).filter(g =>
    g.members.some(m => document.independentVariables.includes(m)),
  ).length;
}

/** Variáveis que podem entrar numa interação: numéricas e que não sejam outra interação. */
export function interactionFactors(document: Pick<RuntimeDocument, 'variables'>): RuntimeVariable[] {
  return document.variables.filter(v => v.representation !== 'text' && v.derivation?.kind !== 'product');
}

/** Interação declarada: produto de duas variáveis, com valores derivados pelo núcleo. */
export function addInteraction(document: RuntimeDocument, a: string, b: string): Patch {
  const factors = interactionFactors(document);
  const first = factors.find(v => v.key === a);
  const second = factors.find(v => v.key === b);
  if (!first || !second || a === b) return {};
  const exists = document.variables.some(
    v => v.derivation?.kind === 'product' && new Set([...v.derivation.factors, a, b]).size === 2,
  );
  if (exists) return {};
  const key = keyFromLabel(`${a} x ${b}`, [document.dependent.key, ...document.variables.map(v => v.key)]);
  return addVariable(document, {
    key,
    label: `${first.label} × ${second.label}`,
    unit: '',
    representation: 'quantitative',
    derivation: { kind: 'product', factors: [a, b] },
  });
}

export const signLabel: Record<ExpectedSign, string> = {
  positive: 'Positivo',
  negative: 'Negativo',
  indeterminate: 'Indeterminado',
};


/** Quantos elementos da amostra já têm valor lançado para a variável explicada. */
export function dependentValueCount(document: Pick<RuntimeDocument, 'dependent' | 'sample'>): number {
  return document.sample.filter(item => document.dependent.key in item.values).length;
}

/** Troca a variável explicada levando os valores lançados para a nova chave. */
export function changeDependent(
  document: Pick<RuntimeDocument, 'dependent'> & ValuesSlice,
  next: RuntimeVariable,
): Patch {
  const from = document.dependent.key;
  return from === next.key ? { dependent: next } : { dependent: next, ...moveValues(document, from, next.key) };
}

export function searchCatalog(entries: CatalogEntry[], query: string): CatalogEntry[] {
  const fold = (text: string) =>
    text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
  const needle = fold(query.trim());
  if (!needle) return entries;
  return entries.filter(item => fold(`${item.label} ${item.hint}`).includes(needle));
}
