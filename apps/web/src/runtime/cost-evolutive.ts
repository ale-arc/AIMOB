/** Valores iniciais e rótulos do método evolutivo (C3). */
import type {
  CostEvolutive,
  CostPrice,
  EvolutiveAdoptedDecision,
  EvolutiveAdoptionRefusal,
  EvolutiveChangedPremise,
  EvolutiveCompatibility,
  EvolutiveDateUpdate,
  EvolutiveExternalReport,
  EvolutiveFactor,
  EvolutiveFactorNature,
  EvolutiveFoundationItem,
  EvolutiveFramingState,
  EvolutiveLand,
  EvolutiveRefusal,
  EvolutiveScenario,
  RuntimeDocument,
} from '@aimob/contracts';
import { newCostComposition, pendingDeclaration } from './cost-composition';
import { framingStateLabels, newCostDepreciation } from './cost-depreciation';
import { nextId } from './income-capitalization';

const pendingPrice = (reason: string): CostPrice => ({ state: 'pending', reason });

/** Troca as evidências citadas; a lista vazia sai do documento. */
export function withEvidence<T extends { evidenceIds?: string[] }>(value: T, ids: string[]): T {
  const { evidenceIds: _, ...rest } = value;
  return (ids.length ? { ...rest, evidenceIds: ids } : rest) as T;
}

export const dimensionLabels: Record<EvolutiveCompatibility['dimension'], string> = {
  property_identity: 'Identidade do imóvel',
  right: 'Direito avaliado',
  area: 'Área',
  condition: 'Condição',
  purpose: 'Finalidade',
  economic_nature: 'Natureza econômica',
};

const dimensions = Object.keys(dimensionLabels) as EvolutiveCompatibility['dimension'][];

function newLand(lands: readonly EvolutiveLand[], designation: string, origin: EvolutiveLand['origin']) {
  return {
    id: nextId('terreno', lands),
    designation,
    origin,
    compatibility: dimensions.map(dimension => ({
      dimension,
      state: 'pending' as const,
      statement: 'Compatibilidade com o avaliando a conferir.',
    })),
  };
}

/** Terreno de laudo externo: tudo pendente até o profissional transcrever o documento. */
export function newExternalLand(lands: readonly EvolutiveLand[], baseDate: string): EvolutiveLand {
  return newLand(lands, 'Terreno do avaliando', {
    kind: 'external',
    report: {
      title: '',
      method: 'market_comparison',
      author: '',
      credential: '',
      baseDate,
      area: pendingPrice('Área a transcrever do laudo.'),
      amount: pendingPrice('Valor a transcrever do laudo.'),
      limitations: '',
    },
  });
}

/** Terreno de decisão adotada nesta base; os selos do registro vão copiados no caso. */
export const newInternalLand = (
  lands: readonly EvolutiveLand[],
  decision: EvolutiveAdoptedDecision,
): EvolutiveLand => newLand(lands, decision.subjectDesignation, { kind: 'internal', decision });

export const landBaseDate = (land: EvolutiveLand) =>
  land.origin.kind === 'internal' ? land.origin.decision.baseDate : land.origin.report.baseDate;

export const newDateUpdate = (): EvolutiveDateUpdate => ({
  indexOrResearch: '',
  period: '',
  formula: '',
  limits: '',
  updatedValue: pendingPrice('Valor atualizado a calcular.'),
});

/** Só o involutivo demonstra a impossibilidade do comparativo. */
export function withLandMethod(
  report: EvolutiveExternalReport,
  method: EvolutiveExternalReport['method'],
): EvolutiveExternalReport {
  const { comparativeImpossibility, ...rest } = report;
  if (method === 'market_comparison') return { ...rest, method };
  return {
    ...rest,
    method,
    comparativeImpossibility:
      comparativeImpossibility ??
      pendingDeclaration('Impossibilidade do comparativo a demonstrar.'),
  };
}

/** Só o fator inferido leva estudo de mercado, na data-base do caso e com o mesmo resultado. */
export function withFactorNature(
  factor: EvolutiveFactor,
  nature: EvolutiveFactorNature,
  baseDate: string,
): EvolutiveFactor {
  const { study, ...rest } = factor;
  if (nature !== 'inferred') return { ...rest, nature };
  return {
    ...rest,
    nature,
    study: study ?? {
      market: '',
      data: '',
      method: '',
      baseDate,
      result: factor.amount,
      limits: '',
      author: pendingDeclaration('Autoria do estudo a declarar.'),
    },
  };
}

/** O fator inferido é o resultado do estudo: os dois mudam juntos. */
export const withFactorAmount = (factor: EvolutiveFactor, amount: CostPrice): EvolutiveFactor => ({
  ...factor,
  amount,
  ...(factor.study ? { study: { ...factor.study, result: amount } } : {}),
});

const pendingItem = (item: EvolutiveFoundationItem['item']): EvolutiveFoundationItem => ({
  item,
  state: 'pending',
  proposedGrade: null,
  statement: 'Julgamento a fazer.',
});

function newScenario(scenarios: readonly EvolutiveScenario[], landId: string): EvolutiveScenario {
  return {
    id: nextId('cenario', scenarios),
    name: '',
    justification: '',
    landId,
    improvements: { kind: 'case' },
    commercialFactor: {
      nature: 'justified',
      amount: pendingPrice('Fator de comercialização a fundamentar.'),
      statement: '',
    },
    foundation: {
      items: [pendingItem(1), pendingItem(2), pendingItem(3)],
      completeReport: pendingDeclaration('Laudo completo a declarar.'),
      nonFramingReview: pendingDeclaration('Revisão do não enquadramento, se houver.'),
    },
  };
}

/** O cenário novo parte do primeiro, que é a referência da comparação. */
export function nextScenario(evolutive: CostEvolutive): EvolutiveScenario {
  const [reference] = evolutive.scenarios;
  if (!reference) return newScenario([], evolutive.lands[0]?.id ?? '');
  return {
    ...structuredClone(reference),
    id: nextId('cenario', evolutive.scenarios),
    name: '',
    justification: '',
  };
}

export function newCostEvolutive(land: EvolutiveLand): CostEvolutive {
  return {
    target: {
      propertyIdentification: pendingDeclaration('Identificação do imóvel a declarar.'),
      evaluatedRight: pendingDeclaration('Direito avaliado a declarar.'),
      area: pendingPrice('Área do avaliando a informar.'),
      condition: pendingDeclaration('Condição do imóvel a declarar.'),
      purpose: pendingDeclaration('Finalidade da avaliação a declarar.'),
    },
    lands: [land],
    scenarios: [newScenario([], land.id)],
  };
}

/** Benfeitorias próprias partem das do caso, quando ele as declara. */
export function ownImprovements(document: RuntimeDocument): EvolutiveScenario['improvements'] {
  const composition = document.costComposition ?? newCostComposition(document.baseDate);
  return {
    kind: 'own',
    composition: structuredClone(composition),
    depreciation: structuredClone(document.costDepreciation ?? newCostDepreciation(composition)),
  };
}

export const compatibilityStateLabels: Record<EvolutiveCompatibility['state'], string> = {
  compatible: 'Compatível',
  mismatch: 'Incompatível',
  pending: 'Pendente',
};

export const landMethodLabels: Record<EvolutiveExternalReport['method'], string> = {
  market_comparison: 'Comparativo direto',
  involutive: 'Involutivo',
};

export const factorNatureLabels: Record<EvolutiveFactorNature, string> = {
  inferred: 'Inferido do mercado',
  justified: 'Justificado',
  arbitrated: 'Arbitrado',
};

export const foundationTopicLabels: Record<EvolutiveFoundationItem['item'], string> = {
  1: 'Valor do terreno',
  2: 'Custo de reedição',
  3: 'Fator de comercialização',
};

export const evolutiveFramingLabels: Record<EvolutiveFramingState, string> = {
  ...framingStateLabels,
  exceeds_sources: 'nível proposto acima do que as fontes sustentam',
};

export const changedPremiseLabels: Record<EvolutiveChangedPremise, string> = {
  land: 'terreno',
  reproduction: 'custo de reprodução',
  depreciation: 'depreciação',
  commercial_factor: 'fator de comercialização',
};

export const evolutiveRefusalLabels: Record<EvolutiveRefusal, string> = {
  contract_not_qualified: 'contrato e família sem qualificação executável',
  sources_not_qualified: 'fontes do caso sem qualificação',
  pending_premises: 'há premissas pendentes',
  land_mismatch: 'o terreno é incompatível com o avaliando',
  land_date_not_reconciled: 'o terreno é de outra data-base, sem atualização declarada',
  land_not_documented: 'o laudo externo do terreno não tem evidência anexada',
  land_unavailable: 'valor do terreno indisponível',
  reedition_refused: 'o custo de reedição foi recusado',
  reedition_unavailable: 'custo de reedição indisponível',
  factor_unavailable: 'fator de comercialização indisponível',
  foundation_not_established: 'fundamentação não estabelecida',
  non_framing_not_reviewed: 'não enquadramento sem revisão profissional',
};

export const evolutiveAdoptionLabels: Record<EvolutiveAdoptionRefusal, string> = {
  contract_not_qualified: 'contrato e família sem qualificação executável',
  no_choice: 'nenhum cenário foi escolhido',
  chosen_scenario_refused: 'o cenário escolhido tem recusas',
};
