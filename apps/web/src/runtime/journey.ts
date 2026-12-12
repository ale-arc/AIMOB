/**
 * Orientação da jornada de avaliação: etapas, estado de cada etapa e pendências navegáveis.
 *
 * O módulo só lê fatos já publicados (documento confirmado, execuções, decisões e laudos) e o
 * documento em edição. Não recalcula estatística, não decide enquadramento e não pratica atos
 * profissionais: uma etapa "confirmada" declara que os dados estão numa revisão, nunca que
 * atendem à norma.
 */
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';

export const journeySteps = [
  'Caso',
  'Variáveis',
  'Avaliandos',
  'Dossiê',
  'Amostra',
  'Modelos',
  'Resultado',
  'Laudo',
  'Histórico',
] as const;

export type JourneyStep = (typeof journeySteps)[number];

export type StepState =
  | 'editing'
  | 'needs-data'
  | 'needs-execution'
  | 'historical'
  | 'professional'
  | 'documental'
  | 'confirmed'
  | 'consultation';

export const stepStateLabel: Record<StepState, string> = {
  editing: 'Em edição',
  'needs-data': 'Requer dados',
  'needs-execution': 'Requer execução',
  historical: 'Execução histórica',
  professional: 'Decisão profissional',
  documental: 'Laudo gerado',
  confirmed: 'Dados confirmados',
  consultation: 'Consulta',
};

export type PendingKind = 'editing' | 'data' | 'execution' | 'professional' | 'documental';

/** Destino de uma pendência: a etapa e, quando houver, o campo, o avaliando ou a execução. */
export type PendingTarget = {
  step: JourneyStep;
  focus?: string;
  subjectId?: string;
  executionId?: string;
};

export type Pending = { id: string; kind: PendingKind; message: string; target: PendingTarget };

export type JourneyMethod = 'regression' | 'factors';

/** Resultado com valor adotável segundo o estado de conclusão do núcleo; a jornada não o julga. */
type ValueResultFact = { id: string; method: string; revision: number };
type DecisionFact = { subjectId: string };
type ReportFact = { status: string };

export type JourneyInput = {
  confirmed: RuntimeAppraisal;
  draft: RuntimeDocument;
  /** Escolha de modelo ainda não confirmada (busca parcial). */
  selectionPending?: boolean;
  /** Só os resultados que o estado de conclusão do núcleo declara adotáveis. */
  executions: readonly ValueResultFact[];
  decisions: readonly DecisionFact[];
  reports: readonly ReportFact[];
  /** Rascunhos dos painéis, fora do documento: também são edição local não registrada. */
  panelEdits?: readonly Pending[];
};

export type JourneyStepView = { step: JourneyStep; state: StepState; pending: Pending[] };

export type Journey = {
  method: JourneyMethod;
  steps: JourneyStepView[];
  pending: Pending[];
  editedSteps: JourneyStep[];
};

/**
 * Seções do documento por etapa: a base da comparação de rascunhos, do indicador de edição e do
 * motivo sugerido. Toda seção pertence a uma etapa; `UnassignedSection` confere isso no tipo.
 */
export const documentSections = {
  Caso: ['title', 'purpose', 'objective', 'baseDate'],
  Variáveis: [
    'dependent',
    'variables',
    'independentVariables',
    'dependentCategory',
    'baseVariable',
    'groupings',
    'interactionVerification',
  ],
  Avaliandos: ['subjects'],
  Dossiê: ['requester', 'marketDiagnosis', 'sharedAssumptions', 'sharedLimitations', 'evidence'],
  Amostra: ['sample', 'sampleImports'],
  Modelos: [
    'transformations',
    'dependentTransformation',
    'confidenceLevel',
    'factors',
    'factorPreparation',
    'modelSearch',
    'searchSelection',
    'methodJustification',
    'inferenceScope',
    'retransformation',
    'incomeSchedule',
    'incomeCapitalization',
    'incomeDcf',
    'involutive',
    'incomeScenarios',
    'costComposition',
    'costDepreciation',
    'costEvolutive',
  ],
  Resultado: ['modelCoherence', 'supportNotes'],
} as const satisfies Record<
  Exclude<JourneyStep, 'Laudo' | 'Histórico'>,
  readonly (keyof RuntimeDocument)[]
>;

type DocumentStep = keyof typeof documentSections;
type UnassignedSection = Exclude<
  keyof RuntimeDocument,
  (typeof documentSections)[DocumentStep][number]
>;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Etapas cujas seções diferem entre dois documentos, na ordem da jornada. */
export function changedSteps(from: RuntimeDocument, to: RuntimeDocument): JourneyStep[] {
  // Uma seção nova no contrato sem etapa deixa de compilar aqui, em vez de mudar sem ser notada.
  const sections: [UnassignedSection] extends [never]
    ? Record<DocumentStep, readonly (keyof RuntimeDocument)[]>
    : never = documentSections;
  return (Object.keys(sections) as DocumentStep[]).filter(step =>
    sections[step].some(key => !same(from[key], to[key])),
  );
}

/**
 * Método ativo: o do resultado adotável mais recente; sem resultado, fatores quando a configuração
 * existe sem variáveis independentes, regressão nos demais casos.
 */
export function activeMethod(document: RuntimeDocument, executions: readonly ValueResultFact[]): JourneyMethod {
  const latest = executions.reduce<ValueResultFact | undefined>(
    (best, run) => (!best || run.revision >= best.revision ? run : best),
    undefined,
  );
  if (latest) return latest.method === 'factors' ? 'factors' : 'regression';
  return factorsConfigured(document) && document.independentVariables.length === 0 ? 'factors' : 'regression';
}

/** Fatores prontos para executar: configuração histórica ou preparação pela bancada (F1). */
const factorsConfigured = (document: RuntimeDocument) =>
  Boolean(document.factors || document.factorPreparation);

function dataPending(draft: RuntimeDocument, method: JourneyMethod): Pending[] {
  const pending: Pending[] = [];
  if (!draft.title.trim()) {
    pending.push({
      id: 'title',
      kind: 'data',
      message: 'Informe o título da avaliação.',
      target: { step: 'Caso', focus: 'journey-case-title' },
    });
  }
  if (draft.subjects.length === 0) {
    pending.push({
      id: 'subjects',
      kind: 'data',
      message: 'Cadastre ao menos um avaliando.',
      target: { step: 'Avaliandos', focus: 'journey-add-subject' },
    });
  }
  if (method === 'regression' && draft.independentVariables.length === 0) {
    pending.push({
      id: 'independent-variables',
      kind: 'data',
      message: 'Escolha as variáveis independentes do modelo.',
      target: { step: 'Variáveis' },
    });
  }
  if (method === 'factors' && !factorsConfigured(draft)) {
    pending.push({
      id: 'factors',
      kind: 'data',
      message: 'Configure o tratamento por fatores.',
      target: { step: 'Modelos' },
    });
  }
  if (!draft.sample.some(row => !row.excluded)) {
    pending.push({
      id: 'sample',
      kind: 'data',
      message: 'A amostra não tem elementos ativos.',
      target: { step: 'Amostra' },
    });
  }
  return pending;
}

function executionPending(
  input: JourneyInput,
  method: JourneyMethod,
  hasEdits: boolean,
): Pending[] {
  const revision = input.confirmed.revision;
  const ofMethod = input.executions.filter(run => run.method === method);
  const current = ofMethod.filter(run => run.revision === revision);
  if (current.length > 0) return [];
  const historical = [...ofMethod].sort((a, b) => b.revision - a.revision)[0];
  const label = method === 'factors' ? 'fatores' : 'regressão';
  if (historical) {
    return [
      {
        id: 'historical-execution',
        kind: 'execution',
        message: `A última ${label} concluída é da revisão ${historical.revision}; a revisão atual é ${revision}.`,
        target: { step: 'Resultado', executionId: historical.id },
      },
    ];
  }
  return [
    {
      id: 'execution',
      kind: 'execution',
      message: hasEdits
        ? `Confirme as alterações e execute a ${label} sobre a revisão confirmada.`
        : `Execute a ${label} sobre a revisão ${revision}.`,
      target: {
        step: 'Modelos',
        focus: method === 'factors' ? 'journey-run-factors' : 'journey-run-regression',
      },
    },
  ];
}

function professionalPending(input: JourneyInput, method: JourneyMethod): Pending[] {
  const hasResult = input.executions.some(run => run.method === method);
  if (!hasResult) return [];
  const decided = new Set(input.decisions.map(decision => decision.subjectId));
  const pending: Pending[] = input.draft.subjects
    .filter(subject => !decided.has(subject.id))
    .map(subject => ({
      id: `decision:${subject.id}`,
      kind: 'professional' as const,
      message: `Adoção de valor ainda não registrada para ${subject.designation}.`,
      target: { step: 'Laudo' as const, subjectId: subject.id, focus: 'journey-decision-reason' },
    }));
  if (input.decisions.length > 0 && !input.reports.some(report => report.status === 'ready')) {
    pending.push({
      id: 'report',
      kind: 'documental',
      message: 'Há decisão registrada sem laudo gerado.',
      // A geração exige escolher a modalidade: a pendência leva ao painel, não a um botão próprio.
      target: { step: 'Laudo', focus: 'journey-report-modality' },
    });
  }
  return pending;
}

function stateOf(step: JourneyStep, pending: Pending[], edited: boolean, input: JourneyInput): StepState {
  if (step === 'Histórico') return 'consultation';
  if (edited) return 'editing';
  if (pending.some(item => item.kind === 'data')) return 'needs-data';
  if (pending.some(item => item.id === 'historical-execution')) return 'historical';
  if (pending.some(item => item.kind === 'execution')) return 'needs-execution';
  if (pending.some(item => item.kind === 'professional' || item.kind === 'documental')) {
    return 'professional';
  }
  if (step === 'Laudo') {
    if (input.reports.some(report => report.status === 'ready')) return 'documental';
    return input.executions.length > 0 ? 'professional' : 'needs-execution';
  }
  return 'confirmed';
}

/** Jornada do caso aberto: estado de cada etapa e pendências com destino navegável. */
export function journey(input: JourneyInput): Journey {
  const method = activeMethod(input.draft, input.executions);
  const editedSteps = changedSteps(input.confirmed.document, input.draft);
  if (input.selectionPending && !editedSteps.includes('Modelos')) editedSteps.push('Modelos');
  const hasEdits = editedSteps.length > 0;
  const editing: Pending[] = editedSteps.map(step => ({
    id: `editing:${step}`,
    kind: 'editing',
    message: 'Alterações locais ainda não confirmadas.',
    target: { step, focus: 'journey-confirm' },
  }));
  const panelEdits = input.panelEdits ?? [];
  for (const { target } of panelEdits) {
    if (!editedSteps.includes(target.step)) editedSteps.push(target.step);
  }
  const pending = [
    ...editing,
    ...panelEdits,
    ...dataPending(input.draft, method),
    ...executionPending(input, method, hasEdits),
    ...professionalPending(input, method),
  ];
  const steps = journeySteps.map(step => {
    const own = pending.filter(item => item.target.step === step && item.kind !== 'editing');
    return { step, state: stateOf(step, own, editedSteps.includes(step), input), pending: own };
  });
  return { method, steps, pending, editedSteps };
}
