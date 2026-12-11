import type {
  CostBudgetComponent,
  CostComposition,
  CostCubComponent,
  CostDeclaration,
  CostRefusal,
  CostSource,
  CostSourceData,
  CostTerm,
} from '@aimob/contracts';
import { nextId } from './income-capitalization';

export const pendingDeclaration = (statement: string): CostDeclaration => ({
  state: 'pending',
  statement,
});

/** Composição inicial: na data-base do caso, sem fontes nem componentes. */
export function newCostComposition(baseDate: string): CostComposition {
  return { currency: 'BRL', baseDate, sources: [], components: [] };
}

/** Fonte nova do tipo pedido, com uma linha de preço pendente para preencher ou importar. */
export function newCostSource(kind: CostSourceData['kind'], sources: readonly CostSource[]): CostSource {
  const pending = { state: 'pending' as const, reason: 'Preço ainda não informado.' };
  return {
    id: nextId(kind === 'budget' ? 'orcamento' : 'cub', sources),
    title: '',
    issuer: '',
    publication: '',
    dateStatement: '',
    region: { state: '' },
    chargeRegime: pendingDeclaration('Regime de encargos a conferir na publicação.'),
    conditionsOfUse: '',
    data:
      kind === 'budget'
        ? {
            kind,
            rows: [
              { id: 'linha-1', serviceKey: '', code: '', description: '', unit: '', unitCost: pending },
            ],
          }
        : {
            kind,
            rows: [
              { id: 'linha-1', standardProject: '', constructionStandard: '', series: '', unitCost: pending },
            ],
          },
    coverage: [],
  };
}

export function newBudgetComponent(
  components: readonly { id: string }[],
): CostBudgetComponent {
  return {
    method: 'budget',
    id: nextId('benfeitoria', components),
    designation: '',
    scopeKeys: [],
    lines: [],
    incidence: { state: 'pending', statement: 'Incidência sobre o custo direto a declarar.' },
    coverage: [],
  };
}

const absentTerm = (coverageKey: string): CostTerm => ({
  state: 'pending',
  coverageKey,
  statement: 'Parcela a declarar.',
});

/** Parcelas do modelo CUB, cada uma com sua chave de cobertura própria. */
export const cubAdditionKeys = {
  OE: 'elevators',
  OI: 'special_installations',
  OFe: 'special_foundations',
  OFd: 'direct_foundations',
} as const;
export const cubRateKeys = {
  A: 'administration',
  F: 'construction_finance',
  L: 'builder_remuneration',
} as const;

export function newCubComponent(
  components: readonly { id: string }[],
  source: CostSource | undefined,
): CostCubComponent {
  const id = nextId('benfeitoria', components);
  const keys = [...Object.values(cubAdditionKeys), ...Object.values(cubRateKeys)];
  return {
    method: 'cub',
    id,
    designation: '',
    scopeKeys: [id],
    sourceId: source?.id ?? '',
    rowId: source?.data.rows[0]?.id ?? '',
    matching: pendingDeclaration('Correspondência do projeto-padrão com a benfeitoria a demonstrar.'),
    areas: [
      {
        id: 'area-1',
        kind: 'real',
        value: '0',
        coefficient: { state: 'pending', reason: 'Coeficiente a calcular ou justificar.' },
        coefficientOrigin: 'calculated',
        criterion: pendingDeclaration('Critério do coeficiente a declarar.'),
        departure: pendingDeclaration('Desvio do parâmetro médio a examinar.'),
      },
    ],
    additions: {
      OE: absentTerm(cubAdditionKeys.OE),
      OI: absentTerm(cubAdditionKeys.OI),
      OFe: absentTerm(cubAdditionKeys.OFe),
      OFd: absentTerm(cubAdditionKeys.OFd),
    },
    rates: {
      A: absentTerm(cubRateKeys.A),
      F: absentTerm(cubRateKeys.F),
      L: absentTerm(cubRateKeys.L),
    },
    coverage: keys.map(key => ({ key, treatment: 'pending', statement: 'Cobertura a examinar.' })),
  };
}

export const declarationStateLabels = {
  declared: 'Declarada',
  not_applicable: 'Não aplicável',
  pending: 'Pendente',
} as const;

export const treatmentLabels = {
  included_in_reference: 'Incluída na referência',
  additional: 'Adicional cobrada',
  not_applicable: 'Não aplicável',
  pending: 'Pendente',
} as const;

export const publicationStateLabels = {
  included: 'Incluída na publicação',
  excluded: 'Excluída da publicação',
  pending: 'Pendente',
} as const;

export const rateRoleLabels = {
  administration: 'Administração da obra',
  construction_finance: 'Custo financeiro da construção',
  builder_remuneration: 'Remuneração da construtora',
  bdi: 'BDI',
} as const;

export const areaKindLabels = {
  real: 'Real',
  useful: 'Útil',
  private: 'Privativa',
  shared: 'Comum',
} as const;

export const coefficientOriginLabels = {
  calculated: 'Calculado',
  estimated: 'Estimado',
  normative_average: 'Parâmetro médio normativo',
} as const;

export const coverageKeyLabels: Record<string, string> = {
  elevators: 'Elevadores (OE)',
  special_installations: 'Instalações especiais (OI)',
  special_foundations: 'Fundações especiais (OFe)',
  direct_foundations: 'Fundações diretas (OFd)',
  administration: 'Administração (A)',
  construction_finance: 'Custo financeiro (F)',
  builder_remuneration: 'Remuneração da construtora (L)',
  bdi: 'BDI',
};

export const costRefusalLabels: Record<CostRefusal, string> = {
  contract_not_qualified: 'contrato e família sem qualificação executável',
  sources_not_qualified: 'fontes de custo do caso sem qualificação',
  pending_premises: 'há premissas pendentes',
  coverage_pending: 'há itens pendentes no mapa de cobertura',
  foundation_deduction_unreconciled: 'dedução de fundações diretas sem cobertura demonstrada',
  reproduction_unavailable: 'reprodução indisponível por parcela pendente',
  reproduction_is_not_reedition: 'reprodução não é custo de reedição (depreciação na etapa C2)',
};

/** Campos da fonte que a planilha pode alimentar, com o rótulo da escolha de coluna. */
export const importFields = {
  budget: [
    ['id', 'Identificador da linha', true],
    ['serviceKey', 'Serviço', true],
    ['code', 'Código', false],
    ['description', 'Descrição', true],
    ['unit', 'Unidade', true],
    ['unitCost', 'Custo unitário', true],
  ],
  cub: [
    ['id', 'Identificador da linha', true],
    ['standardProject', 'Projeto-padrão', true],
    ['constructionStandard', 'Padrão construtivo', true],
    ['series', 'Série', true],
    ['unitCost', 'CUB (R$/m² equivalente)', true],
  ],
} as const;

export const importIssueLabels = {
  blank_row: 'linha em branco',
  missing_value: 'campo obrigatório vazio',
  missing_price: 'preço ausente (fica pendente)',
  invalid_price: 'preço inválido',
  duplicate: 'repetida',
} as const;
