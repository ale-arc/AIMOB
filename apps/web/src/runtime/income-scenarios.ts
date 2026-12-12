import type {
  EconomicNatureKind,
  IncomeAdoptionRefusal,
  IncomeScenarioDimension,
  IncomeScenarioFamily,
  IncomeScenarioPremises,
  IncomeScenarioRole,
  IncomeScenarios,
  RuntimeDocument,
} from '@aimob/contracts';
import { pendingSource } from './income-schedule';
import { dimensionPremises } from './scenario-premises';

export const familyLabels: Record<IncomeScenarioFamily, string> = {
  capitalization: 'Capitalização direta da renda',
  dcf: 'Fluxo de caixa descontado',
  involutive: 'Método involutivo',
};

export const roleLabels: Record<IncomeScenarioRole, string> = {
  base: 'Base',
  adverse: 'Adverso',
  favorable: 'Favorável',
};

export const natureLabels: Record<EconomicNatureKind, string> = {
  urban_property: 'Imóvel urbano',
  hypothetical_urban_land: 'Terreno urbano hipotético',
  autonomous_enterprise: 'Empreendimento autônomo (NBR 14653-4)',
};

export const dimensionLabels: Record<IncomeScenarioDimension, string> = {
  rate: 'Taxa',
  rent_or_price: 'Aluguel ou preço',
  vacancy: 'Vacância',
  default: 'Inadimplência',
  cost: 'Custo',
  recovery: 'Recuperação de encargos',
  cash_flows: 'Fluxos de caixa',
  absorption: 'Absorção',
  timing: 'Cronograma',
  residual: 'Encerramento do horizonte',
  acquisition: 'Aquisição',
};

const dimensionsOf = (family: IncomeScenarioFamily) => [
  ...new Set(dimensionPremises[family].map(premise => premise.dimension)),
];

/** Dimensões que o contrato sabe isolar em cada família (`urban-income-scenarios@1.0.0`). */
export const familyDimensions: Record<IncomeScenarioFamily, readonly IncomeScenarioDimension[]> = {
  capitalization: dimensionsOf('capitalization'),
  dcf: dimensionsOf('dcf'),
  involutive: dimensionsOf('involutive'),
};

export const adoptionRefusalLabels: Record<IncomeAdoptionRefusal, string> = {
  contract_not_qualified: 'contrato ainda não qualificado para adoção',
  no_choice: 'nenhum cenário escolhido com justificativa e responsável',
  no_sensitivity: 'nenhuma sensibilidade individual examinada',
  part4_required: 'empreendimento autônomo exige a NBR 14653-4',
  chosen_scenario_refused: 'o cenário escolhido tem recusas da própria família',
};

/** Premissas da família como estão declaradas no caso; ausentes quando a família não foi declarada. */
export function declaredPremises(
  document: RuntimeDocument,
  family: IncomeScenarioFamily,
): IncomeScenarioPremises | undefined {
  switch (family) {
    case 'capitalization':
      return document.incomeCapitalization
        ? { family, capitalization: document.incomeCapitalization }
        : undefined;
    case 'dcf':
      return document.incomeSchedule && document.incomeDcf
        ? { family, schedule: document.incomeSchedule, dcf: document.incomeDcf }
        : undefined;
    case 'involutive':
      return document.involutive ? { family, involutive: document.involutive } : undefined;
  }
}

export function declaredFamilies(document: RuntimeDocument): IncomeScenarioFamily[] {
  return (['capitalization', 'dcf', 'involutive'] as const).filter(family =>
    declaredPremises(document, family),
  );
}

const copy = <T>(value: T): T => structuredClone(value);

/** Cenários iniciais: adverso e favorável partem de cópias do base, tudo a justificar. */
export function newIncomeScenarios(
  document: RuntimeDocument,
  family: IncomeScenarioFamily,
): IncomeScenarios | undefined {
  const premises = declaredPremises(document, family);
  if (!premises) return undefined;
  return {
    family,
    economicNature: {
      kind: family === 'involutive' ? 'hypothetical_urban_land' : 'urban_property',
      source: pendingSource('Natureza econômica do objeto a fundamentar.'),
    },
    base: { name: 'Base', justification: '' },
    adverse: { name: 'Adverso', justification: '', premises: copy(premises) },
    favorable: { name: 'Favorável', justification: '', premises: copy(premises) },
    sensitivities: [],
  };
}

export function nextSensitivityId(scenarios: IncomeScenarios): string {
  const used = new Set(scenarios.sensitivities.map(item => item.id));
  let index = scenarios.sensitivities.length + 1;
  while (used.has(`sensibilidade-${index}`)) index += 1;
  return `sensibilidade-${index}`;
}

export { copy as copyPremises };
