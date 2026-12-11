import type { RuntimeExecution } from '@aimob/contracts';

export const reviewOutcomeLabels: Record<'accepted' | 'pending' | 'rejected', string> = {
  accepted: 'aceito',
  pending: 'pendente — não abre adoção',
  rejected: 'rejeitado — não abre adoção',
};
export const methodLabel: Record<string, string> = {
  regression: 'Regressão',
  'model-search': 'Busca de modelos',
  factors: 'Fatores',
};

export const statusLabel: Record<RuntimeExecution['status'], string> = {
  completed: 'Concluída',
  failed: 'Falhou',
};

export const diagnosticLabel: Record<string, string> = {
  homoscedasticity: 'Homocedasticidade',
  influence: 'Influência',
  multicollinearity: 'Multicolinearidade',
  normality: 'Normalidade',
  outliers: 'Valores atípicos',
  autocorrelation: 'Autocorrelação',
};

export const diagnosticStatus: Record<string, string> = {
  met: 'Verificado',
  warning: 'Requer análise',
  manual: 'Conferência profissional',
  failed: 'Não atendido',
};

export const reportStatusLabel: Record<string, string> = {
  generating: 'Gerando e validando',
  ready: 'Pronto',
  failed: 'Falhou',
};
