import type {
  FactorDocumentaryFraming,
  FactorMeanIntervalResult,
  RuntimeExecution,
} from '@aimob/contracts';

/**
 * Leituras derivadas da F5 (plano documental, conversão) precisam vir da execução congelada
 * escolhida: nunca de outra execução, de outra revisão ou de outro avaliando.
 */
export function frozenSourceMismatch(
  source: FactorDocumentaryFraming['source'],
  execution: RuntimeExecution,
  result: FactorMeanIntervalResult,
): boolean {
  const head = result.scope.currentHead;
  return (
    source.executionId !== execution.id ||
    source.appraisalId !== execution.appraisalId ||
    source.revision !== execution.revision ||
    source.subjectId !== result.subject_property_id ||
    source.inputHash !== execution.inputHash ||
    source.resultHash !== execution.resultHash ||
    source.documentHash !== head.documentHash ||
    source.canonicalSampleHash !== head.canonicalSampleHash
  );
}
