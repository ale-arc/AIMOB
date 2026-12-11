import { useState } from 'react';
import type { LocalProfile } from '../api';

/**
 * Escolhas da etapa Laudo que sobrevivem à troca de etapa: responsável, registro, decisão e
 * julgamento selecionados. Ficam na bancada para que voltar ao Laudo não as perca.
 */
export function useReportSelection(profile: LocalProfile | undefined) {
  const [professional, setProfessional] = useState(profile?.evaluatorName ?? '');
  const [registration, setRegistration] = useState(profile?.professionalRegistration ?? '');
  const [decisionId, setDecisionId] = useState('');
  const [framingReviewId, setFramingReviewId] = useState('');

  // Perfil carregado ou alterado depois da abertura preenche só os campos ainda vazios.
  const evaluatorName = profile?.evaluatorName;
  const professionalRegistration = profile?.professionalRegistration;
  const [seenProfile, setSeenProfile] = useState({ evaluatorName, professionalRegistration });
  if (
    seenProfile.evaluatorName !== evaluatorName ||
    seenProfile.professionalRegistration !== professionalRegistration
  ) {
    setSeenProfile({ evaluatorName, professionalRegistration });
    if (evaluatorName) setProfessional(previous => previous || evaluatorName);
    if (professionalRegistration) {
      setRegistration(previous => previous || professionalRegistration);
    }
  }

  return {
    professional,
    setProfessional,
    registration,
    setRegistration,
    decisionId,
    setDecisionId,
    framingReviewId,
    setFramingReviewId,
  };
}

export type ReportSelection = ReturnType<typeof useReportSelection>;
