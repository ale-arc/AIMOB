import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { AdoptionBasis, AimobClient, DecimalInterval, DecisionInput } from './api';
import { readAdoptedValue, sameDecimal, scaled, toPtBrInput } from './decimal';
import type { PanelDraftRegistry } from './panel-drafts';

/** Posição do valor em relação a um intervalo; `null` quando o intervalo está indisponível. */
export type Placement = 'inside' | 'outside' | null;

export type ValueReading =
  | { kind: 'empty' }
  | { kind: 'invalid'; message: string }
  | {
      kind: 'read';
      canonical: string;
      equalsEstimate: boolean;
      deviationPercent: number;
      arbitration: Placement;
      marketValue: Placement;
      price: Placement;
    };

export function placement(canonical: string, interval: DecimalInterval | null): Placement {
  if (!interval) return null;
  const value = scaled(canonical);
  return scaled(interval.low) <= value && value <= scaled(interval.high) ? 'inside' : 'outside';
}

/** Lê o texto digitado contra a base para adoção, com a mesma precisão da guarda do núcleo. */
export function readAgainstBasis(text: string, basis: AdoptionBasis): ValueReading {
  if (!text.trim()) return { kind: 'empty' };
  let canonical: string;
  try {
    canonical = readAdoptedValue(text);
  } catch (error) {
    return { kind: 'invalid', message: error instanceof Error ? error.message : String(error) };
  }
  const estimate = Number(basis.pointEstimate);
  return {
    kind: 'read',
    canonical,
    equalsEstimate: sameDecimal(canonical, basis.pointEstimate),
    deviationPercent: ((Number(canonical) - estimate) / estimate) * 100,
    arbitration: placement(canonical, basis.arbitrationInterval),
    marketValue: placement(canonical, basis.admissibleValueInterval.marketValue),
    price: placement(canonical, basis.admissibleValueInterval.price),
  };
}

type Draft = { text: string; key: string; edited: boolean };
type StoredAdoption = { key: string; text: string; insufficiency: string };
const adoptionDraftKey = 'adoption';

/**
 * Valor adotado em edição. A estimativa exata pré-preenche o campo a cada troca de execução ou
 * avaliando, salvo se o avaliador o editou: aí nada é sobrescrito e `staleEdit` avisa.
 * Pré-preencher é edição de rascunho; adotar continua sendo `recordDecision`, explícito.
 */
export function useAdoption({
  client,
  appraisalId,
  executionId,
  subjectId,
  registry,
}: {
  client: AimobClient;
  appraisalId: string;
  executionId: string | undefined;
  subjectId: string;
  /** Registro de rascunhos da bancada: torna o valor e a justificativa editados recuperáveis. */
  registry?: PanelDraftRegistry;
}) {
  const basisQuery = useQuery({
    queryKey: ['adoption-basis', appraisalId, executionId, subjectId],
    queryFn: () => client.adoptionBasis(appraisalId, executionId ?? '', subjectId),
    enabled: Boolean(executionId && subjectId),
    retry: false,
  });
  const basis = executionId && subjectId ? basisQuery.data : undefined;
  const key = basis ? `${basis.executionId}/${basis.subjectId}` : '';
  const [draft, setDraft] = useState<Draft>({ text: '', key: '', edited: false });
  const [insufficiency, setInsufficiency] = useState('');
  const stored = registry?.drafts[adoptionDraftKey] as StoredAdoption | undefined;
  if (basis && stored?.key === key && !draft.edited) {
    // Rascunho recuperado para a mesma execução e avaliando: volta como edição, nunca como adoção.
    setDraft({ text: stored.text, key, edited: true });
    setInsufficiency(stored.insufficiency);
  } else if (basis && draft.key !== key && !draft.edited) {
    setDraft({ text: toPtBrInput(basis.pointEstimate), key, edited: false });
  }
  const remember = (text: string, justification: string) =>
    registry?.update(adoptionDraftKey, () => ({ key, text, insufficiency: justification }));
  const forget = () => {
    registry?.update(adoptionDraftKey, () => undefined);
    setInsufficiency('');
    if (basis) setDraft({ text: toPtBrInput(basis.pointEstimate), key, edited: false });
  };
  // A estimativa pré-preenchida de outra base (a nova ainda carregando ou indisponível) não é
  // exibida nem enviada: seria a estimativa de outro par execução/avaliando.
  const text = !draft.edited && draft.key !== key ? '' : draft.text;
  const reading = basis ? readAgainstBasis(text, basis) : null;
  const outsideField = reading?.kind === 'read' && reading.arbitration === 'outside';
  return {
    basisQuery,
    basis,
    text,
    reading,
    outsideField,
    /** O valor foi editado sob outra base e não foi substituído pela estimativa atual. */
    staleEdit: Boolean(basis) && draft.edited && draft.key !== key,
    insufficiency,
    setInsufficiency: (justification: string) => {
      setInsufficiency(justification);
      remember(text, justification);
    },
    edit: (next: string) => {
      setDraft({ text: next, key, edited: true });
      remember(next, insufficiency);
    },
    /** Volta à estimativa e encerra o rascunho: descarte explícito do valor editado. */
    restore: forget,
    /** Encerra o rascunho sem mudar o campo: o valor passou a pertencer à decisão registrada. */
    settle: () => registry?.update(adoptionDraftKey, () => undefined),
    /** Campos da decisão vindos do painel; lança a mensagem do leitor se o valor for inválido. */
    decisionFields: (): Pick<DecisionInput, 'value' | 'arbitrationInsufficiency'> => ({
      value: readAdoptedValue(text),
      ...(outsideField ? { arbitrationInsufficiency: { justification: insufficiency } } : {}),
    }),
  };
}

export type Adoption = ReturnType<typeof useAdoption>;
