import { queryOptions } from '@tanstack/react-query';
import type {
  FactorDocumentaryFraming,
  FactorMeanIntervalResult,
  RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';
import { frozenSourceMismatch } from './factor-frozen-source';

export type FactorPlanItem = FactorDocumentaryFraming['table3']['items'][number];

export const factorItemLabels: Record<FactorPlanItem['key'], string> = {
  characterization: 'Caracterização do avaliando',
  effective_data_count: 'Quantidade efetiva de dados',
  market_data_identification: 'Identificação dos dados de mercado',
  adjustment_interval: 'Intervalo de ajuste do conjunto',
};
export const factorRequirementLabels: Record<string, string> = {
  full_report_modality: 'Modalidade de laudo completo',
  complete_address_and_source_identification: 'Endereço e identificação completa das fontes',
  adopted_value_equals_central_tendency_point_estimate:
    'Adoção própria elegível coincidente com a média candidata',
};

/** Leitura do plano documental, recusada quando a origem não é a execução congelada escolhida. */
export const factorPlanQuery = (
  client: AimobClient,
  execution: RuntimeExecution,
  result: FactorMeanIntervalResult,
) =>
  queryOptions({
    queryKey: ['factor-documentary-framing', execution.id, execution.resultHash],
    retry: false,
    queryFn: async () => {
      const framing = await client.factorDocumentaryFraming(execution.id);
      if (frozenSourceMismatch(framing.source, execution, result)) {
        throw new Error('Plano documental diverge da execução congelada escolhida.');
      }
      return framing;
    },
  });
