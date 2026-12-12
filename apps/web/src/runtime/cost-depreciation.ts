import type {
  CostApproach,
  CostComposition,
  CostDepreciation,
  CostDepreciationMemory,
  CostDepreciationTreatment,
  CostFoundationItem,
  CostRecomposition,
  CostReeditionRefusal,
  CostTechnicalDatum,
} from '@aimob/contracts';
import { pendingDeclaration } from './cost-composition';
import { nextId } from './income-capitalization';

const pendingDatum = (statement: string): CostTechnicalDatum => ({ state: 'pending', statement });

/** Memória nova: tudo pendente até o profissional declarar; nada vira zero. */
export function newMemory(members: number): CostDepreciationMemory {
  return {
    homogeneity:
      members > 1
        ? pendingDeclaration('Homogeneidade técnica do grupo a demonstrar.')
        : { state: 'not_applicable', statement: 'Componente único.' },
    cause: pendingDeclaration('Causa da perda a declarar.'),
    inspection: pendingDeclaration('Vistoria a registrar.'),
    age: pendingDatum('Idade a apurar.'),
    usefulLife: pendingDatum('Vida útil a apurar.'),
    condition: pendingDeclaration('Estado de conservação a declarar.'),
    hypotheses: pendingDeclaration('Hipóteses a declarar.'),
    basis: pendingDeclaration('Fundamento da depreciação a declarar.'),
  };
}

export function coefficientApproach(): CostApproach {
  return {
    method: 'documented_coefficient',
    residual: {
      amount: { state: 'pending', reason: 'Valor residual a medir.' },
      basis: pendingDeclaration('Memória do residual a declarar.'),
    },
    coefficient: {
      kind: 'loss_rate',
      amount: { state: 'pending', reason: 'Coeficiente a documentar.' },
      source: pendingDeclaration('Fonte do coeficiente a declarar.'),
    },
  };
}

export function analyticalApproach(): CostApproach {
  return {
    method: 'analytical',
    recompositionIds: [],
    inclusion: { state: 'pending', statement: 'Conciliação com a reprodução a fazer.' },
    scopeMap: [],
  };
}

export function newTreatment(
  componentIds: string[],
  treatments: readonly { id: string }[],
): CostDepreciationTreatment {
  return {
    id: nextId('tratamento', treatments),
    componentIds,
    memory: newMemory(componentIds.length),
    approach: coefficientApproach(),
  };
}

export function newRecomposition(recompositions: readonly { id: string }[]): CostRecomposition {
  return {
    id: nextId('recomposicao', recompositions),
    designation: '',
    scopeKeys: [],
    lines: [],
    incidence: { state: 'pending', statement: 'Incidência a declarar.' },
    coverage: [],
  };
}

const pendingItem = (item: CostFoundationItem['item'], componentIds: string[]): CostFoundationItem => ({
  item,
  state: 'pending',
  proposedGrade: null,
  componentIds,
  statement: 'Julgamento sobre todo o escopo a fazer.',
});

/** Depreciação inicial: um tratamento por coeficiente para cada benfeitoria da composição. */
export function newCostDepreciation(composition: CostComposition): CostDepreciation {
  const ids = composition.components.map(component => component.id);
  const treatments: CostDepreciationTreatment[] = [];
  for (const id of ids) treatments.push(newTreatment([id], treatments));
  return {
    treatments,
    recompositions: [],
    foundation: {
      items: [pendingItem(1, ids), pendingItem(2, ids), pendingItem(3, ids)],
      completeReport: pendingDeclaration('Laudo completo a declarar.'),
      nonFramingReview: pendingDeclaration('Revisão do não enquadramento, se houver.'),
    },
  };
}

export const technicalDatumLabels = {
  declared: 'Declarada (anos)',
  not_applicable: 'Não aplicável ao método',
  pending: 'Pendente',
} as const;

export const coefficientKindLabels = {
  loss_rate: 'Taxa de perda d',
  remaining_coefficient: 'Coeficiente remanescente k (d = 1 − k)',
} as const;

export const inclusionLabels = {
  excluded: 'A reprodução não contém o reparo',
  included: 'A reprodução já contém o reparo',
  pending: 'Pendente',
} as const;

export const foundationItemLabels = {
  1: 'Custo direto',
  2: 'BDI e indiretos',
  3: 'Depreciação',
} as const;

export const foundationStateLabels = {
  pending: 'Pendente',
  not_met: 'Não atendido',
  not_applicable: 'Não aplicável',
  declared: 'Nível declarado',
} as const;

export const framingStateLabels = {
  pending: 'pendente: sem grau global',
  unsupported_not_applicable: 'item não aplicável sem regra de enquadramento',
  not_enquadrado_candidate: 'candidato a não enquadramento, com revisão profissional',
  declared_candidate: 'grau candidato declarado',
} as const;

export const reeditionRefusalLabels: Record<CostReeditionRefusal, string> = {
  contract_not_qualified: 'contrato e família sem qualificação executável',
  sources_not_qualified: 'fontes de custo do caso sem qualificação',
  reproduction_refused: 'a reprodução tem pendência, cobertura aberta ou valor indisponível',
  pending_premises: 'há premissas da depreciação pendentes',
  reedition_unavailable: 'custo de reedição indisponível',
};
