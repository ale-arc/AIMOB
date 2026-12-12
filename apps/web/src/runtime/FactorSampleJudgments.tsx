import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Schema } from 'effect';
import {
  factorSampleJudgmentCommandSchema,
  factorSampleJudgmentsContract,
  hasIndividualReason,
  type FactorProfessionalDeclaration,
  type FactorSampleActFact,
  type FactorSampleJudgmentCommand,
  type FactorSamplePriorExclusion,
  type FactorSampleReceiptFact,
  type FactorSanitationPreviewResult,
  type RuntimeAppraisal,
  type RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';

type Props = {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  execution: RuntimeExecution;
  result: FactorSanitationPreviewResult;
  disabled: boolean;
  onSaved: (next: RuntimeAppraisal) => void;
};

const actionLabel = { exclude: 'Excluído', retain: 'Mantido', reintroduce: 'Reintroduzido' } as const;

/** Receipt whose open trajectory continues from the current head of this same preview. */
function continues(receipt: FactorSampleReceiptFact | undefined, props: Props) {
  const document = receipt?.document;
  return (
    !!document &&
    document.cursorState === 'open' &&
    document.prefixAfter !== null &&
    document.previewRef?.executionId === props.execution.id &&
    document.afterHead.revision === props.appraisal.revision &&
    document.afterHead.documentHash === props.appraisal.documentHash
  );
}

/**
 * Atos individuais sobre a prévia de Chauvenet (F4). A prévia é contexto: cada observação
 * recebe motivo próprio e evidências examinadas; o núcleo grava atos, recibo e revisão juntos.
 */
export function FactorSampleJudgments(props: Props) {
  const { client, appraisal, disabled, onSaved } = props;
  const [receipt, setReceipt] = useState<FactorSampleReceiptFact>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const declaration = useQuery({
    queryKey: ['factor-professional-declaration'],
    queryFn: () => client.factorProfessionalDeclaration(),
    retry: false,
  });
  const acts = useQuery({
    queryKey: ['factor-sample-acts', appraisal.id, appraisal.revision],
    queryFn: () => client.listFactorSampleActs(appraisal.id),
  });

  async function record(command: FactorSampleJudgmentCommand) {
    setBusy(true);
    setError('');
    try {
      const outcome = await client.confirmFactorSampleJudgments(appraisal.id, command);
      setReceipt(outcome.receipt);
      onSaved(outcome.appraisal);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Não foi possível registrar os atos.');
    } finally {
      setBusy(false);
    }
  }

  const ready = !disabled && !busy && !!declaration.data;
  return (
    <section className="runtime-card" aria-label="Atos individuais da amostra">
      <h3>Atos individuais da amostra</h3>
      <p>
        A prévia é contexto congelado, não qualificação. Cada exclusão, manutenção ou reinclusão
        exige exame humano da observação e motivo próprio; nenhum ato habilita precisão ou adoção.
      </p>
      {declaration.data && (
        <p>
          Autor dos atos: {declaration.data.professionalName} · {declaration.data.registration}{' '}
          (perfil local; a declaração não comprova habilitação).
        </p>
      )}
      {declaration.error && <p role="alert">{declaration.error.message}</p>}
      {error && <p role="alert">{error}</p>}
      {declaration.data && (
        <PrefixForm
          key={`${appraisal.revision}/${receipt?.id ?? 'origem'}`}
          {...props}
          declaration={declaration.data}
          parent={continues(receipt, props) ? receipt : undefined}
          enabled={ready}
          onRecord={record}
        />
      )}
      {declaration.data && (
        <Reintroduction
          key={`reinclusao/${appraisal.revision}`}
          {...props}
          declaration={declaration.data}
          acts={acts.data ?? []}
          enabled={ready}
          onRecord={record}
        />
      )}
      {receipt && (
        <p aria-label="Último recibo">
          Recibo {receipt.id}: revisão {receipt.document.beforeHead.revision} →{' '}
          {receipt.document.afterHead.revision}. Trajetória{' '}
          {receipt.document.cursorState === 'open' ? 'aberta' : 'encerrada'}.
        </p>
      )}
      <div className="runtime-table-wrap">
        <table>
          <caption>Atos individuais registrados</caption>
          <thead>
            <tr>
              <th scope="col">Elemento e ação</th>
              <th scope="col">Motivo individual</th>
              <th scope="col">Autor e data</th>
              <th scope="col">Selo</th>
            </tr>
          </thead>
          <tbody>
            {(acts.data ?? []).map(act => (
              <tr key={act.id}>
                <th scope="row" className="runtime-row-header">
                  {act.document.elementId} · {actionLabel[act.document.action]}
                </th>
                <td>{act.document.justification}</td>
                <td>
                  {act.document.professionalFacts.professionalName} · {act.document.recordedAt}
                </td>
                <td>{act.hash.slice(0, 12)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

type FormProps = Props & {
  declaration: FactorProfessionalDeclaration;
  enabled: boolean;
  onRecord: (command: FactorSampleJudgmentCommand) => Promise<void>;
};

function common(props: FormProps) {
  return {
    contract: factorSampleJudgmentsContract,
    idempotencyKey: crypto.randomUUID(),
    subjectId: props.result.subject_property_id,
    expectedHead: { revision: props.appraisal.revision, documentHash: props.appraisal.documentHash },
    professional: {
      credentialId: props.declaration.credentialId,
      credentialHash: props.declaration.credentialHash,
    },
  };
}

function EvidenceChoice({
  props,
  label,
  chosen,
  onChange,
}: {
  props: FormProps;
  label: string;
  chosen: readonly string[];
  onChange: (next: string[]) => void;
}) {
  const files = (props.appraisal.document.evidence ?? []).filter(file =>
    file.subjectIds.includes(props.result.subject_property_id),
  );
  return (
    <>
      {files.map(file => (
        <label className="runtime-checkbox" key={file.id}>
          <input
            type="checkbox"
            checked={chosen.includes(file.id)}
            onChange={event =>
              onChange(
                event.target.checked ? [...chosen, file.id] : chosen.filter(id => id !== file.id),
              )
            }
          />
          Evidência examinada para {label}: {file.originalName}
        </label>
      ))}
    </>
  );
}

function basis(props: FormProps, chosen: readonly string[]) {
  return {
    kind: 'observation_review' as const,
    evidenceRefs: (props.appraisal.document.evidence ?? [])
      .filter(file => chosen.includes(file.id))
      .map(file => ({ evidenceId: file.id, sha256: file.artifact.sha256 })),
  };
}

function PrefixForm(props: FormProps & { parent: FactorSampleReceiptFact | undefined }) {
  const { execution, result, parent, enabled, onRecord } = props;
  const [count, setCount] = useState(0);
  const [reasons, setReasons] = useState<Record<string, string>>({});
  const [files, setFiles] = useState<Record<string, string[]>>({});
  const [error, setError] = useState('');
  const before = parent?.document.prefixAfter ?? 0;
  const origin = parent ? true : execution.revision === props.appraisal.revision;
  const rounds = result.preview.rounds.slice(before);
  const removable = rounds.filter(
    (round, index) =>
      round.decision === 'remove_simulated' &&
      !!round.candidate &&
      rounds.slice(0, index).every(previous => previous.decision === 'remove_simulated'),
  );
  const chosen = removable.slice(0, count);
  const reasoned = (rounds: typeof chosen) =>
    rounds.every(round => hasIndividualReason(reasons[round.candidate!.elementId] ?? ''));
  const canApply = enabled && origin && chosen.length > 0 && reasoned(chosen);
  const next = removable[0];
  const canRetain = enabled && origin && !!next && reasoned([next]);

  async function submit(kind: 'apply_prefix' | 'retain_next') {
    if (!execution.resultHash) return;
    const decisions = (kind === 'apply_prefix' ? chosen : [next!]).map(round => {
      const id = round.candidate!.elementId;
      return {
        roundIndex: round.index,
        elementId: id,
        inputStateHash: round.inputStateHash,
        outputStateHash: round.outputStateHash,
        basis: basis(props, files[id] ?? []),
        justification: reasons[id] ?? '',
      };
    });
    const cursor = {
      preview: {
        executionId: execution.id,
        inputHash: execution.inputHash,
        snapshotHash: execution.snapshotHash,
        resultHash: execution.resultHash,
        sanitationPreviewContract: result.sanitation_preview_contract,
        criterionRef: result.criterion_ref,
        initialStateHash: result.preview.initialStateHash,
      },
      continuedFrom: parent ? { receiptId: parent.id, hash: parent.hash } : null,
      confirmedPrefixCount: before,
    };
    const first = decisions[0]!;
    const operation =
      kind === 'apply_prefix'
        ? { kind, cursor, decisions }
        : {
            kind,
            cursor,
            roundIndex: first.roundIndex,
            elementId: first.elementId,
            inputStateHash: first.inputStateHash,
            basis: first.basis,
            justification: first.justification,
          };
    try {
      await onRecord(
        Schema.decodeUnknownSync(factorSampleJudgmentCommandSchema)({
          ...common(props),
          ...operation,
        }),
      );
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Comando fora do contrato publicado.');
    }
  }

  return (
    <fieldset disabled={!enabled}>
      <legend>Prefixo de exclusões da trajetória</legend>
      {parent && (
        <p>
          Continuação do recibo {parent.id}: {before} rodada(s) já confirmada(s).
        </p>
      )}
      {!origin && (
        <p>
          A prévia partiu de outra revisão. Produza nova prévia para julgar a amostra atual.
        </p>
      )}
      {!removable.length && (
        <p>Nenhuma retirada simulada a examinar. O estado de parada não aprova a amostra.</p>
      )}
      {removable.map((round, index) => {
        const id = round.candidate!.elementId;
        return (
          <div key={round.index}>
            <label className="runtime-checkbox">
              <input
                type="checkbox"
                checked={index < count}
                onChange={event => setCount(event.target.checked ? index + 1 : index)}
              />
              Excluir {id} · rodada {round.index}
            </label>
            <label>
              Motivo individual de {id}
              <textarea
                value={reasons[id] ?? ''}
                onChange={event => setReasons(previous => ({ ...previous, [id]: event.target.value }))}
              />
            </label>
            <EvidenceChoice
              props={props}
              label={id}
              chosen={files[id] ?? []}
              onChange={next => setFiles(previous => ({ ...previous, [id]: next }))}
            />
          </div>
        );
      })}
      {error && <p role="alert">{error}</p>}
      <button type="button" disabled={!canApply} onClick={() => void submit('apply_prefix')}>
        Registrar exclusões por exame humano
      </button>
      {next?.candidate && (
        <button type="button" disabled={!canRetain} onClick={() => void submit('retain_next')}>
          Manter {next.candidate.elementId} e encerrar a trajetória
        </button>
      )}
      <p>
        Selecionar uma rodada inclui as anteriores: o prefixo é sempre consecutivo. Cada elemento
        recebe um ato próprio; o comando grava um recibo e uma revisão.
      </p>
    </fieldset>
  );
}

function Reintroduction(props: FormProps & { acts: readonly FactorSampleActFact[] }) {
  const { client, appraisal, acts, enabled, onRecord } = props;
  const [element, setElement] = useState('');
  const [prior, setPrior] = useState('');
  const [reason, setReason] = useState('');
  const [files, setFiles] = useState<string[]>([]);
  const [error, setError] = useState('');
  const history = useQuery({
    queryKey: ['history', appraisal.id, appraisal.revision],
    queryFn: () => client.listAppraisalHistory(appraisal.id),
    enabled: !!element,
  });
  const row = appraisal.document.sample.find(item => item.id === element && item.excluded);
  // Só a revisão conferida tem documento para servir de referência; o incidente fica de fora.
  const revisions = (history.data ?? []).filter(item => item.kind === 'verified');
  const excludedIn = (revision: number) =>
    revisions
      .find(item => item.revision === revision)
      ?.document.sample.find(item => item.id === element)?.excluded;
  type Reference = { key: string; label: string; reference: FactorSamplePriorExclusion };
  const fromActs: Reference[] = acts
    .filter(act => act.document.action === 'exclude' && act.document.elementId === element)
    .map(act => ({
      key: `ato:${act.id}`,
      label: `Ato de exclusão de ${element} · ${act.document.recordedAt}`,
      reference: { kind: 'f4_act', actId: act.id, hash: act.hash },
    }));
  const fromRevisions: Reference[] = [];
  for (const item of revisions) {
    if (!excludedIn(item.revision)) continue;
    if (item.revision === 1) {
      fromRevisions.push({
        key: 'baseline',
        label: 'Exclusão na criação do caso (revisão 1)',
        reference: { kind: 'audited_baseline', revision: 1, documentHash: item.documentHash },
      });
    } else if (excludedIn(item.revision - 1) === false) {
      fromRevisions.push({
        key: `revisao:${item.revision}`,
        label: `Exclusão na revisão ${item.revision}`,
        reference: {
          kind: 'audited_revision',
          revision: item.revision,
          documentHash: item.documentHash,
        },
      });
    }
  }
  const references = [...fromActs, ...fromRevisions];
  const selected = references.find(item => item.key === prior);
  const ready =
    enabled &&
    !!row &&
    !!selected &&
    hasIndividualReason(reason) &&
    reason.trim() !== row.justification.trim();

  async function submit() {
    if (!row || !selected) return;
    try {
      await onRecord(
        Schema.decodeUnknownSync(factorSampleJudgmentCommandSchema)({
          ...common(props),
          kind: 'reintroduce',
          elementId: row.id,
          priorExclusion: selected.reference,
          basis: basis(props, files),
          justification: reason,
        }),
      );
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : 'Comando fora do contrato publicado.');
    }
  }

  return (
    <fieldset disabled={!enabled}>
      <legend>Reinclusão de observação excluída</legend>
      <label>
        Elemento para reinclusão
        <select
          value={element}
          onChange={event => {
            setElement(event.target.value);
            setPrior('');
          }}
        >
          <option value="">Selecione um elemento excluído</option>
          {appraisal.document.sample
            .filter(item => item.excluded)
            .map(item => (
              <option key={item.id} value={item.id}>
                {item.id}
              </option>
            ))}
        </select>
      </label>
      {row && <p>Motivo atual preservado: {row.justification}</p>}
      <label>
        Exclusão que sustenta a reinclusão
        <select value={prior} onChange={event => setPrior(event.target.value)}>
          <option value="">Selecione a exclusão histórica exata</option>
          {references.map(item => (
            <option key={item.key} value={item.key}>
              {item.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Motivo novo da reinclusão
        <textarea value={reason} onChange={event => setReason(event.target.value)} />
      </label>
      {row && (
        <EvidenceChoice props={props} label={row.id} chosen={files} onChange={setFiles} />
      )}
      {error && <p role="alert">{error}</p>}
      <button type="button" disabled={!ready} onClick={() => void submit()}>
        Registrar reinclusão com motivo novo
      </button>
      <p>A reinclusão cria ato e revisão novos; não reexecuta nem restaura resultados.</p>
    </fieldset>
  );
}
