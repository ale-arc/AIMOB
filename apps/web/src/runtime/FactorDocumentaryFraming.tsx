import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type {
  FactorDocumentaryFraming as Framing,
  FactorMeanIntervalResult,
  RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';
import { frozenSourceMismatch } from './factor-frozen-source';

const itemLabels: Record<Framing['table3']['items'][number]['key'], string> = {
  characterization: 'Caracterização do avaliando',
  effective_data_count: 'Quantidade efetiva de dados',
  market_data_identification: 'Identificação dos dados de mercado',
  adjustment_interval: 'Intervalo de ajuste do conjunto',
};
const stateLabels: Record<Framing['table3']['items'][number]['state'], string> = {
  pending: 'Pendente',
  computed_limited: 'Componente limitado calculado',
  not_enquadrado: 'Não enquadrado',
  unavailable: 'Indisponível',
};
const requirementLabels: Record<string, string> = {
  full_report_modality: 'Modalidade de laudo completo',
  complete_address_and_source_identification: 'Endereço e identificação completa das fontes',
  adopted_value_equals_central_tendency_point_estimate:
    'Adoção própria elegível coincidente com a média candidata',
};

/** Consulta explícita do plano documental da execução IC80 selada; nada é gravado. */
export function FactorDocumentaryFramingRead({
  client,
  execution,
  result,
}: {
  client: AimobClient;
  execution: RuntimeExecution;
  result: FactorMeanIntervalResult;
}) {
  const [requested, setRequested] = useState(false);
  const plan = useQuery({
    queryKey: ['factor-documentary-framing', execution.id, execution.resultHash],
    enabled: requested,
    retry: false,
    queryFn: async () => {
      const framing = await client.factorDocumentaryFraming(execution.id);
      if (frozenSourceMismatch(framing.source, execution, result)) {
        throw new Error('Plano documental diverge da execução congelada escolhida.');
      }
      return framing;
    },
  });
  return (
    <>
      <button
        disabled={plan.isFetching}
        onClick={() => (requested ? void plan.refetch() : setRequested(true))}
      >
        Consultar plano documental de fatores
      </button>
      {plan.error && <p role="alert">{plan.error.message}</p>}
      {plan.data && !plan.error && <FactorDocumentaryFraming framing={plan.data} />}
    </>
  );
}

/** Plano documental das Tabelas 3 e 4: itens profissionais pendentes e teto só hipotético. */
export function FactorDocumentaryFraming({ framing }: { framing: Framing }) {
  const { source, table3, table4, hypothetical } = framing;
  return (
    <section className="runtime-card" aria-label="Plano documental de fatores">
      <h3>Plano documental de enquadramento de fatores</h3>
      <p>
        Origem congelada: revisão {source.revision}. Perfil {source.profile.label}{' '}
        {source.profile.profileVersion}. A leitura não substitui a origem pela revisão atual.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Tabela 3: itens de fundamentação de fatores</caption>
          <thead>
            <tr>
              <th scope="col">Item</th>
              <th scope="col">Apuração</th>
              <th scope="col">Estado</th>
              <th scope="col">Classe candidata</th>
              <th scope="col">Teto do item</th>
              <th scope="col">Pontos candidatos</th>
              <th scope="col">Motivo</th>
            </tr>
          </thead>
          <tbody>
            {table3.items.map(item => (
              <tr key={item.id}>
                <th scope="row">
                  {item.id} · {itemLabels[item.key]}
                </th>
                <td>
                  {item.evaluation === 'professional'
                    ? 'Exame profissional'
                    : 'Componente quantitativo'}
                </td>
                <td>{stateLabels[item.state]}</td>
                <td>{item.candidateGrade ?? 'Ausente'}</td>
                <td>{item.gradeCeiling ?? 'Não publicado'}</td>
                <td>{item.points ?? 'Ausentes'}</td>
                <td>{item.reasons.join(' ')}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <h4>Tabela 4: fundamentação efetiva pendente</h4>
      <p>Total e grau de fundamentação efetivos ausentes. {table4.reason}</p>
      <ul>
        {table4.gradeIIIRequirements.map(requirement => (
          <li key={requirement.key}>
            {requirementLabels[requirement.key] ?? requirement.key}: pendente.
          </li>
        ))}
      </ul>
      <aside className="runtime-notice" aria-label="Hipótese documental favorável">
        <h4>Hipótese documental favorável, não comprovada</h4>
        <p>
          Teto somente hipotético: {hypothetical.candidateGrade ?? 'indisponível'}. Pontos
          assumidos: {hypothetical.assumedPoints ?? 'indisponíveis'}.
        </p>
        <ul>
          {hypothetical.assumptions.map(assumption => (
            <li key={assumption}>{assumption}</li>
          ))}
        </ul>
      </aside>
      <p>
        Precisão, adoção pontual e intervalar e conclusão do laudo permanecem bloqueadas neste
        plano.{' '}
        {framing.scientificQualification.status === 'qualified_in_scope'
          ? 'IC80 qualificado no escopo do estudo da família.'
          : 'Qualificação científica não estabelecida.'}
      </p>
    </section>
  );
}
