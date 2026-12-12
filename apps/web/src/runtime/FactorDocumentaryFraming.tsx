import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type {
  FactorDocumentaryFraming as Framing,
  FactorMeanIntervalResult,
  RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';
import {
  factorItemLabels,
  factorPlanQuery,
  factorRequirementLabels,
  type FactorPlanItem,
} from './factor-plan';

const stateLabels: Record<FactorPlanItem['state'], string> = {
  pending: 'Pendente',
  computed_limited: 'Componente limitado calculado',
  not_enquadrado: 'Não enquadrado',
  unavailable: 'Indisponível',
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
  const plan = useQuery({ ...factorPlanQuery(client, execution, result), enabled: requested });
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

/**
 * Plano documental das Tabelas 3 e 4: itens profissionais pendentes e teto só hipotético. O grau
 * dos itens 1 e 3 é registrado na etapa Laudo (`FactorFramingPanel`), sem mudar este plano.
 */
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
                  {item.id} · {factorItemLabels[item.key]}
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
      <p>Registre a avaliação dos itens 1 e 3 e o grau final na etapa Laudo.</p>
      <ul>
        {table4.gradeIIIRequirements.map(requirement => (
          <li key={requirement.key}>
            {factorRequirementLabels[requirement.key] ?? requirement.key}: pendente.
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
