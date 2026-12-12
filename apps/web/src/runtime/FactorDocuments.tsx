import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type {
  FactorAdoptionDomain,
  FactorDocument,
  FactorMeanIntervalResult,
  RuntimeExecution,
} from '@aimob/contracts';
import { integrityIncidents, verifiedRecords, type AimobClient } from './api';
import { formatNumeric, unavailable } from './numeric-format';
import { IntegrityIncidentNotes } from './workbench/shared/IntegrityIncidentNote';

const reasonOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Memória de evidências do IC80 selado, prontidão e domínio de adoção; nada conclui o laudo. */
export function FactorDocuments({
  client,
  execution,
  result,
}: {
  client: AimobClient;
  execution: RuntimeExecution;
  result: FactorMeanIntervalResult;
}) {
  const queryClient = useQueryClient();
  const listKey = ['factor-documents', execution.appraisalId];
  const documents = useQuery({
    queryKey: listKey,
    retry: false,
    queryFn: () => client.listFactorDocuments(execution.appraisalId),
  });
  const own = verifiedRecords(documents.data ?? []).filter(
    document => document.executionId === execution.id,
  );
  const generate = useMutation({
    mutationFn: () =>
      client.generateFactorDocument(
        execution.id,
        result.subject_property_id,
        globalThis.crypto.randomUUID(),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: listKey }),
  });
  const adoption = useMutation({
    mutationFn: () =>
      client.factorAdoptionDomain(execution.appraisalId, {
        executionId: execution.id,
        subjectId: result.subject_property_id,
        objective: 'market_value',
        kind: 'central',
        intervalRequested: true,
      }),
  });
  return (
    <section className="runtime-card" aria-label="Memória de tratamento por fatores">
      <h3>Memória de tratamento por fatores</h3>
      <p>
        Rascunho de evidências do cálculo congelado, com plano documental e conversão. Não
        constitui laudo concluído: revisão e assinaturas seguem pendentes. A responsabilidade só
        traz a decisão de adoção registrada antes de gerar a memória.
      </p>
      <button disabled={generate.isPending} onClick={() => generate.mutate()}>
        Gerar memória de evidências (DOCX)
      </button>
      {generate.error && <p role="alert">{reasonOf(generate.error)}</p>}
      {documents.error && <p role="alert">{reasonOf(documents.error)}</p>}
      {own.length > 0 && (
        <ul aria-label="Memórias desta execução">
          {own.map(document => (
            <FactorDocumentItem key={document.id} client={client} document={document} />
          ))}
        </ul>
      )}
      {/* O incidente não diz de que execução é: aparece em todas as do caso. */}
      <IntegrityIncidentNotes record="Memória" incidents={integrityIncidents(documents.data ?? [])} />
      <button disabled={adoption.isPending} onClick={() => adoption.mutate()}>
        Consultar domínio de adoção central
      </button>
      {adoption.error && <p role="alert">{reasonOf(adoption.error)}</p>}
      {adoption.data && <AdoptionDomain domain={adoption.data} />}
    </section>
  );
}

function FactorDocumentItem({ client, document }: { client: AimobClient; document: FactorDocument }) {
  const [requested, setRequested] = useState(false);
  const readiness = useQuery({
    queryKey: ['factor-document-readiness', document.id],
    enabled: requested,
    retry: false,
    queryFn: () => client.factorDocumentReadiness(document.id),
  });
  const exported = useMutation({ mutationFn: () => client.exportFactorDocumentDocx(document.id) });
  return (
    <li>
      Memória de {new Date(document.createdAt).toLocaleString('pt-BR')} — SHA-256{' '}
      <code>{document.artifact.sha256.slice(0, 12)}</code>{' '}
      <button disabled={exported.isPending} onClick={() => exported.mutate()}>
        Exportar DOCX
      </button>{' '}
      <button
        disabled={readiness.isFetching}
        onClick={() => (requested ? void readiness.refetch() : setRequested(true))}
      >
        Consultar prontidão
      </button>
      {exported.data?.exported && <p>Memória exportada para {exported.data.path}.</p>}
      {exported.error && <p role="alert">{reasonOf(exported.error)}</p>}
      {readiness.error && <p role="alert">{reasonOf(readiness.error)}</p>}
      {readiness.data && (
        <ul aria-label="Prontidão da memória">
          {readiness.data.checks.map(check => (
            <li key={check.key}>
              {check.satisfied ? 'Atendido' : 'Pendente'}: {check.label}
              {check.reason ? ` — ${check.reason}` : ''}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

type Evidence = FactorAdoptionDomain['evidence'];
type Limits = Evidence['profileBand'];
/** The two limits, or why the engine published neither (the contract demands the reason). */
const range = ({ lower, upper, reason }: Limits) =>
  lower === null || upper === null
    ? unavailable(String(reason))
    : `[${formatNumeric(lower, 2)}; ${formatNumeric(upper, 2)}]`;

const CONFIDENCE = 'IC80 da média (I)';
const BAND = 'Campo de arbítrio (B)';
const ADMISSIBLE = 'I∩B, sem cobertura de 80% herdada';
/** The intervals of the IC80 the engine left without limits, the only ones a blocked domain shows. */
const missingLimits = (evidence: Evidence) =>
  (
    [
      [CONFIDENCE, evidence.candidateInterval],
      [BAND, evidence.profileBand],
      [ADMISSIBLE, evidence.intersection],
    ] as const
  ).filter(([, limits]) => limits.state === 'unavailable');

/** Central adoption of the IC80 (#47): C as the point; I, B and I∩B apart, without coverage on I∩B. */
function AdoptionDomain({ domain }: { domain: FactorAdoptionDomain }) {
  const evaluation = domain.evaluationInterval;
  const missing = missingLimits(domain.evidence);
  return (
    <div aria-label="Domínio de adoção central">
      {domain.eligible ? (
        <>
          <p>Adoção central elegível: valor de mercado igual a C = {formatNumeric(domain.adoptedValue, 2)}.</p>
          {evaluation && (
            <ul aria-label="Avaliação intervalar">
              <li>{CONFIDENCE}: {range(evaluation.confidenceInterval)}</li>
              <li>{BAND}: {range(evaluation.profileBand)}</li>
              <li>{ADMISSIBLE}: {range(evaluation.admissible)}</li>
            </ul>
          )}
        </>
      ) : (
        <>
          <p>
            Adoção central bloqueada: nenhum valor, intervalo de avaliação ou probabilidade é
            atribuído ao IC80 da média.
          </p>
          {missing.length > 0 && (
            <ul aria-label="Limites ausentes">
              {missing.map(([label, limits]) => (
                <li key={label}>
                  {label}: {range(limits)}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      <ul>
        {domain.reasons.map(reason => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
    </div>
  );
}
