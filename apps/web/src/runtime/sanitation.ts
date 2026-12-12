import type { RuntimeDocument, SanitationFamily } from '@aimob/contracts';
import { formatNumeric } from './numeric-format';

/** Mínimo de caracteres não brancos da justificativa profissional (`domain::justification`). */
export const JUSTIFICATION_MIN = 10;
export const JUSTIFICATION_MAX = 4000;

type Comparable = RuntimeDocument['sample'][number];
export type SanitationOrigin = NonNullable<Comparable['sanitation']>;

/** Decisão individual da exclusão assistida ou da restauração de um elemento. */
export interface ElementDecision {
  elementId: string;
  justification: string;
  origin?: SanitationOrigin | undefined;
}

const OPERATORS = { '>=': '≥', '>': '>', '<': '<' } as const;

/**
 * Critério da família com o operador que o motor aplicou, como `|r| ≥ 2`. Execução anterior à
 * publicação do operador mostra só o limiar.
 */
export function criterionText(family: SanitationFamily): string {
  const threshold = formatNumeric(family.threshold, 4);
  if (family.operator === undefined) return `limiar ${threshold}`;
  const symbol = family.criterion === 'studentized_residual' ? 'r' : family.label;
  return `${family.absolute ? `|${symbol}|` : symbol} ${OPERATORS[family.operator]} ${threshold}`;
}

/** Linhas da faixa do resíduo studentizado, rotuladas pelo limiar efetivo que o motor publica. */
export function studentizedGuides(band: { readonly low: number; readonly high: number }) {
  const label = (value: number) => formatNumeric(value, 4);
  return [
    { kind: 'horizontal', y: band.high, label: `+${label(band.high)}` },
    { kind: 'horizontal', y: band.low, label: `−${label(Math.abs(band.low))}` },
  ] as const;
}

export function nonWhitespaceLength(text: string): number {
  return [...text].filter(character => !/\s/u.test(character)).length;
}

/** Mensagem visível para justificativa fora do intervalo aceito pelo núcleo, ou null. */
export function justificationProblem(text: string): string | null {
  const length = nonWhitespaceLength(text);
  if (length < JUSTIFICATION_MIN) {
    return `A justificativa precisa de ao menos ${JUSTIFICATION_MIN} caracteres não brancos (tem ${length}).`;
  }
  if (length > JUSTIFICATION_MAX) {
    return `A justificativa aceita até ${JUSTIFICATION_MAX} caracteres não brancos.`;
  }
  return null;
}

const decimal = (value: number) =>
  formatNumeric(value, 4);

/** Justificativa pré-preenchida com critério, estatística, limiar e execução; sempre editável. */
export function suggestedJustification(input: {
  elementId: string;
  criterionLabel: string;
  statistic?: number | undefined;
  threshold?: number | undefined;
  executionId: string;
}): string {
  const measure =
    input.statistic === undefined
      ? input.criterionLabel
      : `${input.criterionLabel} ${decimal(input.statistic)}` +
        (input.threshold === undefined ? '' : ` (limiar ${decimal(input.threshold)})`);
  return (
    `Exclusão assistida do elemento ${input.elementId}: ${measure}, ` +
    `apontado pela execução ${input.executionId}. ` +
    'Origem do dado examinada antes da decisão profissional.'
  );
}

/** Aplica N decisões como N alterações individuais da amostra, cada uma com a sua justificativa. */
export function applyDecisions(
  document: RuntimeDocument,
  decisions: readonly ElementDecision[],
  excluded: boolean,
): RuntimeDocument {
  const byId = new Map(decisions.map(decision => [decision.elementId, decision]));
  const sample = document.sample.map(row => {
    const decision = byId.get(row.id);
    if (!decision) return row;
    const next: Comparable = Object.fromEntries(
      Object.entries(row).filter(([key]) => key !== 'sanitation'),
    ) as Comparable;
    const decided = { ...next, excluded, justification: decision.justification.trim() };
    return excluded && decision.origin ? { ...decided, sanitation: decision.origin } : decided;
  });
  if (sample.filter(row => byId.has(row.id)).length !== byId.size) {
    throw new Error('Elemento da decisão ausente da amostra atual.');
  }
  return { ...document, sample };
}

/** Sugestão de execução cujo hash de amostra difere do atual é obsoleta e inaplicável. */
export function isStale(executionSampleHash: string, currentSampleHash: string | undefined) {
  return !currentSampleHash || executionSampleHash !== currentSampleHash;
}
