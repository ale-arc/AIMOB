import type { Dispatch, SetStateAction } from 'react';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import type { AimobClient } from '../../api';
import type { DocumentPatch } from '../../document';
import type { JourneyStep } from '../../journey';

/** Campos opcionais do documento que uma etapa pode retirar por inteiro. */
export type RemovableField =
  | 'marketDiagnosis'
  | 'sharedAssumptions'
  | 'sharedLimitations'
  | 'requester'
  | 'inferenceScope'
  | 'retransformation'
  | 'modelSearch'
  | 'incomeSchedule'
  | 'incomeCapitalization'
  | 'incomeDcf'
  | 'involutive'
  | 'incomeScenarios'
  | 'costComposition'
  | 'costDepreciation'
  | 'costEvolutive';

export type DocumentChange = (patch: DocumentPatch, remove?: RemovableField) => void;

/** Executa uma operação marcando a bancada como ocupada e exibindo a falha no alerta comum. */
export type Act = (action: () => Promise<void>) => Promise<void>;

/**
 * O que a bancada compartilha com as etapas: a avaliação confirmada, o rascunho em edição e o
 * estado da operação em curso. Cada etapa declara só a parte de que precisa.
 */
export type StepProps = {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  document: RuntimeDocument;
  /** Falso enquanto uma operação está em curso. */
  canEdit: boolean;
  /** O rascunho tem alterações ainda não confirmadas. */
  dirty: boolean;
  pending: boolean;
  change: DocumentChange;
  setDocument: Dispatch<SetStateAction<RuntimeDocument>>;
  onSaved: (next: RuntimeAppraisal) => void;
  openStep: (step: JourneyStep) => void;
  act: Act;
};
