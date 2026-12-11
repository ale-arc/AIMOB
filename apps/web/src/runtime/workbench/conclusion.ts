import type { ConclusionState, SubjectConclusion } from '../api';

/**
 * Leitura do estado de conclusão projetado pelo núcleo. Nada aqui decide adotabilidade, vínculo
 * de julgamento ou justificativa: só localiza o que o núcleo já respondeu.
 */

/** O par execução × avaliando, como o núcleo o projetou. */
export function conclusionPair(
  state: ConclusionState | undefined,
  executionId: string | undefined,
  subjectId: string,
): SubjectConclusion | undefined {
  return state?.executions
    .find(execution => execution.executionId === executionId)
    ?.subjects.find(subject => subject.subjectId === subjectId);
}

/** Execuções com valor adotável para algum avaliando, na ordem do núcleo. */
export function valueResults(state: ConclusionState | undefined) {
  return (state?.executions ?? [])
    .filter(execution => execution.subjects.some(subject => subject.refusal === null))
    .map(({ executionId, method, revision }) => ({ id: executionId, method, revision }));
}
