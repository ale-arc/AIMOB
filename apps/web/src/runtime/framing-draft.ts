import { formatNumeric } from './numeric-format';

/**
 * Pure helpers for the framing review draft: engine facts as a starting point and the explicit
 * copy of a sealed review. Nothing here decides a conclusion; the core validates on record.
 */
type Json = Record<string, unknown>;
export type DraftMark = 'copied' | 'review';
export type FramingDraft = {
  grades: Record<string, string>;
  texts: Record<string, string>;
  procedures: Record<string, string>;
  conclusions: Record<string, string>;
  selectedFiles: Record<string, string[]>;
  finalGrade: string;
  reason: string;
  precisionReason: string;
  estimand: string;
  limitations: string;
  marks: Record<string, DraftMark>;
  sourceReviewId: string;
};
export type DraftItem = { id: string; evaluation: string; candidate_grade: string | null; status: string };
export type DraftContext = {
  items: readonly DraftItem[];
  diagnostics: Json;
  activeElementIds: readonly string[];
  evidenceIds: ReadonlySet<string>;
};

const record = (value: unknown): Json =>
  value && typeof value === 'object' && !Array.isArray(value) ? (value as Json) : {};
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const text = (value: unknown): string => (typeof value === 'string' ? value : '');
const number = (value: unknown): number | null =>
  typeof value === 'number' && Number.isFinite(value) ? value : null;
const format = (value: number | null) =>
  value == null ? 'indisponível' : formatNumeric(value, 4);

/** Threshold the engine declared for a diagnostic, when any. */
export function diagnosticThreshold(diagnostic: unknown): number | null {
  const details = record(record(diagnostic).details);
  return number(details.significance_level) ?? number(details.threshold) ?? number(details.vif_threshold);
}

const statusLabels: Record<string, string> = {
  met: 'dentro do limiar',
  warning: 'fora do limiar (alerta)',
  manual: 'exige análise manual',
};
export const diagnosticStatusLabel = (status: unknown) => statusLabels[text(status)] ?? text(status);

/** Whether the engine actually ran the test, so the review may start from its facts. */
export const engineExecuted = (key: string, diagnostic: unknown) =>
  key !== 'robust_comparison' && record(diagnostic).execution_status === 'completed';

/**
 * The test a statistical answer relies on: the diagnostic itself or, in autocorrelation, whose
 * diagnostic is never executed as a whole, the qualified Breusch-Godfrey LM(1) inside it.
 */
function answeredTest(key: string, diagnostic: unknown): Json | undefined {
  if (key !== 'autocorrelation') return engineExecuted(key, diagnostic) ? record(diagnostic) : undefined;
  const bg = record(record(record(record(diagnostic).details).tests).breusch_godfrey);
  return bg.execution_status === 'completed' && number(bg.p_value) != null ? bg : undefined;
}

/** Facts of the executed test in pt-BR, declaring the execution of origin. Never a conclusion. */
export function engineAnalysis(diagnostic: unknown, executionId: string): string {
  const d = record(diagnostic);
  return `Teste executado no motor na execução ${executionId} (${text(d.name)}): estatística ${format(number(d.statistic))}; valor-p ${format(number(d.p_value))}; limiar ${format(diagnosticThreshold(d))}; status ${diagnosticStatusLabel(d.status)}. ${text(d.message)}`.trim();
}

/** Initial procedures and analyses: executed tests start from the engine, the rest stay manual. */
export function engineDraft(diagnostics: Json, keys: readonly string[], executionId: string) {
  const procedures: Record<string, string> = {};
  const texts: Record<string, string> = {};
  for (const key of keys) {
    if (engineExecuted(key, diagnostics[key])) {
      procedures[key] = 'statistical';
      texts[key] = engineAnalysis(diagnostics[key], executionId);
    } else procedures[key] = 'manual';
  }
  return { procedures, texts };
}

/** Side of the declared threshold: p-value against significance, or the VIF against its limit. */
const side = (diagnostic: Json) => {
  const details = record(diagnostic.details);
  const [value, threshold] =
    number(details.vif_threshold) != null
      ? [number(diagnostic.statistic), number(details.vif_threshold)]
      : [number(diagnostic.p_value), number(details.significance_level)];
  return value == null || threshold == null ? null : value >= threshold;
};
function diagnosticChanged(before: unknown, after: unknown) {
  const a = record(before);
  const b = record(after);
  return (
    a.execution_status !== b.execution_status ||
    a.status !== b.status ||
    side(a) !== side(b)
  );
}
const sameIds = (a: readonly string[], b: readonly string[]) =>
  a.length === b.length && [...a].sort().every((id, index) => id === [...b].sort()[index]);

/**
 * Copies texts, grades, conclusions and still-existing evidence of a sealed review. Anything whose
 * evidence changed (candidate grade, status, threshold side, active elements) returns with an
 * empty conclusion and the "review" mark.
 */
export function draftFromReview(
  review: { id: string; document: Json },
  context: DraftContext,
): FramingDraft {
  const doc = review.document;
  const draft: FramingDraft = {
    grades: {}, texts: {}, procedures: {}, conclusions: {}, selectedFiles: {}, marks: {},
    finalGrade: text(doc.finalGrade), reason: text(doc.justification),
    precisionReason: text(record(doc.precisionJustification).justification),
    estimand: text(record(doc.transformedEstimand).estimand),
    limitations: text(record(doc.transformedEstimand).limitations),
    sourceReviewId: review.id,
  };
  const before = list(doc.activeElementIds).map(text);
  const elementsChanged = !Array.isArray(doc.activeElementIds) || !sameIds(before, context.activeElementIds);
  const copyStatement = (key: string, statement: Json) => {
    draft.texts[key] = text(statement.justification);
    draft.selectedFiles[key] = list(statement.evidenceIds).map(text).filter(id => context.evidenceIds.has(id));
  };
  const sealedItems = list(record(doc.framing).items).map(record);
  for (const judgment of list(doc.itemJudgments).map(record)) {
    const id = text(judgment.itemId);
    const current = context.items.find(item => item.id === id);
    if (!current) continue;
    copyStatement(id, judgment);
    const sealed = sealedItems.find(item => item.id === id) ?? {};
    const changed =
      current.evaluation === 'professional'
        ? id === '3' && elementsChanged
        : sealed.candidate_grade !== current.candidate_grade || sealed.status !== current.status;
    draft.marks[id] = changed ? 'review' : 'copied';
    if (current.evaluation === 'professional') draft.grades[id] = changed ? '' : text(judgment.grade);
  }
  for (const reviewed of list(doc.diagnosticReviews).map(record)) {
    const key = text(reviewed.key);
    const now = context.diagnostics[key];
    const sealed =
      key === 'robust_comparison' ? doc.robustComparison : record(doc.diagnosticEvidence)[key];
    copyStatement(key, reviewed);
    let procedure = text(reviewed.procedure);
    let changed = elementsChanged || diagnosticChanged(sealed, now);
    if (procedure === 'statistical') {
      const test = answeredTest(key, now);
      if (!test) procedure = 'manual';
      changed ||= !test || answeredTest(key, sealed)?.conditional_hypothesis_result !== test.conditional_hypothesis_result;
    }
    draft.procedures[key] = procedure;
    draft.conclusions[key] = changed ? '' : text(reviewed.conclusion);
    draft.marks[key] = changed ? 'review' : 'copied';
  }
  for (const requirement of list(doc.additionalRequirements).map(record)) {
    copyStatement(text(requirement.key), requirement);
    draft.marks[text(requirement.key)] = 'copied';
  }
  return draft;
}
