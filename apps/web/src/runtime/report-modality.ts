import type { ReportKind, ReportRecord, ReportTarget } from './api';

/** Etapas da bancada para onde uma pendência do laudo leva. */
export type ReportStep =
  | 'Caso'
  | 'Variáveis'
  | 'Dossiê'
  | 'Amostra'
  | 'Modelos'
  | 'Resultado'
  | 'Laudo';

const fieldStep: Record<string, ReportStep> = {
  title: 'Caso',
  purpose: 'Caso',
  objective: 'Caso',
  baseDate: 'Caso',
  requester: 'Dossiê',
  marketDiagnosis: 'Dossiê',
  sharedAssumptions: 'Dossiê',
  sharedLimitations: 'Dossiê',
  variables: 'Variáveis',
  dependentCategory: 'Variáveis',
  baseVariable: 'Variáveis',
  sample: 'Amostra',
  methodJustification: 'Modelos',
  modelCoherence: 'Resultado',
};

/** Etapa que resolve a pendência: campo do caso, dossiê do avaliando, enquadramento ou decisão. */
export function targetStep(target: ReportTarget): ReportStep {
  switch (target.kind) {
    case 'field':
      return fieldStep[target.field ?? ''] ?? 'Caso';
    case 'subject':
      return 'Dossiê';
    case 'framing':
    case 'decision':
      return 'Laudo';
  }
}

export const reportKindLabel: Record<ReportKind, string> = {
  full: 'Completo',
  simplified: 'Simplificado',
};

/** Modalidade de um laudo gerado; os anteriores à escolha são completos de versão anterior. */
export function reportModalityLabel(report: ReportRecord): string {
  const modality = report.seal?.modality;
  return modality ? reportKindLabel[modality] : 'Completo (versão anterior)';
}
