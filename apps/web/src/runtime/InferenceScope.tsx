import type {
  InferenceSelectionDeclaration,
  RegressionMethodResult,
  RuntimeInferenceScope,
} from '@aimob/contracts';
import { formatNumeric } from './numeric-format';
import { inferenceSerialScopeSchema } from '@aimob/contracts';
import { Schema } from 'effect';
import { useState } from 'react';
import { readNumber } from './decimal';

const selectionLabel: Record<InferenceSelectionDeclaration['kind'], string> = {
  unknown: 'Origem desconhecida',
  pre_specified: 'Modelo e transformações previamente especificados',
  same_sample_material_choice: 'Escolhas materiais orientadas por esta amostra',
};

const serialLabel = {
  admitted_scope: 'Escopo serial admitido para exame',
  out_of_scope: 'Sequência fora do escopo serial inicial',
  undeclared: 'Sequência serial não declarada',
} as const;

function emptySelection(kind: string): InferenceSelectionDeclaration | undefined {
  if (kind === 'unknown') return { kind };
  if (kind === 'pre_specified') return { kind, justification: '', sourceReference: '' };
  if (kind === 'same_sample_material_choice') return { kind, justification: '', criteria: [] };
  return undefined;
}

/** Declaração profissional da origem das escolhas e da sequência serial, gravada no documento. */
export function InferenceScopeEditor({
  scope,
  activeIds,
  disabled,
  onChange,
  onRemove,
}: {
  scope: RuntimeInferenceScope | undefined;
  activeIds: readonly string[];
  disabled: boolean;
  onChange: (scope: RuntimeInferenceScope) => void;
  onRemove: () => void;
}) {
  const selection = scope?.selection;
  function choose(kind: string) {
    const next = emptySelection(kind);
    if (next) onChange({ ...scope, selection: next });
    else onRemove();
  }
  return (
    <section className="runtime-card" aria-label="Escopo declarado da inferência">
      <h2>Escopo declarado da inferência</h2>
      <p>
        A declaração registra a origem das escolhas; a qualificação estatística permanece
        independente. Busca de modelos nesta amostra continua registrada mesmo após uma declaração
        posterior.
      </p>
      <label>
        Origem das escolhas para inferência
        <select
          disabled={disabled}
          value={selection?.kind ?? ''}
          onChange={event => choose(event.target.value)}
        >
          <option value="">Sem declaração registrada</option>
          {Object.entries(selectionLabel).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {selection && selection.kind !== 'unknown' && (
        <label>
          Justificativa da declaração de origem
          <textarea
            disabled={disabled}
            value={selection.justification}
            onChange={event =>
              onChange({ ...scope, selection: { ...selection, justification: event.target.value } })
            }
          />
        </label>
      )}
      {selection?.kind === 'pre_specified' && (
        <label>
          Referência da especificação prévia
          <input
            disabled={disabled}
            value={selection.sourceReference}
            onChange={event =>
              onChange({
                ...scope,
                selection: { ...selection, sourceReference: event.target.value },
              })
            }
          />
        </label>
      )}
      {selection?.kind === 'same_sample_material_choice' && (
        <label>
          Critérios das escolhas materiais (um por linha)
          <textarea
            disabled={disabled}
            value={selection.criteria.join('\n')}
            onChange={event =>
              onChange({
                ...scope,
                selection: { ...selection, criteria: event.target.value.split('\n') },
              })
            }
          />
        </label>
      )}
      {scope && (
        <SerialScopeEditor
          scope={scope}
          activeIds={activeIds}
          disabled={disabled}
          onChange={onChange}
        />
      )}
    </section>
  );
}

function SerialScopeEditor({
  scope,
  activeIds,
  disabled,
  onChange,
}: {
  scope: RuntimeInferenceScope;
  activeIds: readonly string[];
  disabled: boolean;
  onChange: (scope: RuntimeInferenceScope) => void;
}) {
  const serial = scope.serial;
  const [editing, setEditing] = useState(!!serial);
  const [sequence, setSequence] = useState(serial?.sequence ?? '');
  const [orderingKey, setOrderingKey] = useState(serial?.orderingKey ?? '');
  const [positions, setPositions] = useState<Record<string, string>>(() =>
    Object.fromEntries(
      Object.entries(serial?.positions ?? {}).map(([id, value]) => [id, String(value)]),
    ),
  );
  const [lagged, setLagged] = useState(serial ? (serial.containsLaggedDependent ? 'yes' : 'no') : '');
  const [normal, setNormal] = useState(serial?.assumptions?.normalErrorJustification ?? '');
  const [variance, setVariance] = useState(
    serial?.assumptions?.constantVarianceJustification ?? '',
  );
  const [independent, setIndependent] = useState(
    serial?.assumptions?.independentErrorJustification ?? '',
  );
  const [error, setError] = useState('');

  function record() {
    setError('');
    try {
      if (!lagged) throw new Error('Declare se o modelo contém a dependente defasada.');
      const assumptions = [normal, variance, independent].some(value => value.trim())
        ? {
            normalErrorJustification: normal,
            constantVarianceJustification: variance,
            independentErrorJustification: independent,
          }
        : undefined;
      const declared = Schema.decodeUnknownSync(inferenceSerialScopeSchema)({
        sequence,
        orderingKey,
        positions: Object.fromEntries(
          activeIds.map(id => {
            const position = positions[id]?.trim();
            if (!position) throw new Error(`Informe a posição serial de ${id}.`);
            return [id, readNumber(position)];
          }),
        ),
        containsLaggedDependent: lagged === 'yes',
        ...(assumptions ? { assumptions } : {}),
      });
      onChange({ ...scope, serial: declared });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Declaração serial inválida.');
    }
  }

  function remove() {
    const next = { ...scope };
    delete next.serial;
    onChange(next);
    setEditing(false);
  }

  return (
    <section aria-label="Declaração da sequência serial">
      <h3>Sequência serial opcional</h3>
      <p>
        A ordem deve ser informada por elemento ativo. Importação, ordem das linhas e regularidade
        não qualificam os pressupostos.
      </p>
      {!editing ? (
        <button disabled={disabled} onClick={() => setEditing(true)}>
          Declarar sequência serial
        </button>
      ) : (
        <fieldset disabled={disabled}>
          <legend>Uma sequência e sua sustentação</legend>
          <div className="runtime-form-grid">
            <label>
              Identificação da sequência serial
              <input value={sequence} onChange={event => setSequence(event.target.value)} />
            </label>
            <label>
              Chave de ordenação serial
              <input value={orderingKey} onChange={event => setOrderingKey(event.target.value)} />
            </label>
            <label>
              O modelo contém a dependente defasada?
              <select value={lagged} onChange={event => setLagged(event.target.value)}>
                <option value="">Declare esta condição</option>
                <option value="no">Não</option>
                <option value="yes">Sim — fora do protocolo serial inicial</option>
              </select>
            </label>
          </div>
          <div className="runtime-table-wrap">
            <table aria-label="Posições seriais declaradas">
              <thead>
                <tr>
                  <th scope="col">Elemento ativo</th>
                  <th scope="col">Posição na chave declarada</th>
                </tr>
              </thead>
              <tbody>
                {activeIds.map(id => (
                  <tr key={id}>
                    <th scope="row">{id}</th>
                    <td>
                      <input
                        aria-label={`Posição serial de ${id}`}
                        value={positions[id] ?? ''}
                        onChange={event =>
                          setPositions(previous => ({ ...previous, [id]: event.target.value }))
                        }
                      />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p>
            Sem sustentação dos três pressupostos, deixe os três campos vazios. A sequência
            permanece evidência limitada, com o motivo publicado pelo motor.
          </p>
          <label>
            Sustentação da normalidade dos erros
            <textarea value={normal} onChange={event => setNormal(event.target.value)} />
          </label>
          <label>
            Sustentação da variância constante
            <textarea value={variance} onChange={event => setVariance(event.target.value)} />
          </label>
          <label>
            Sustentação da independência dos erros
            <textarea value={independent} onChange={event => setIndependent(event.target.value)} />
          </label>
          <div className="runtime-actions">
            <button onClick={record}>Registrar sequência no rascunho</button>
            {serial && <button onClick={remove}>Remover declaração serial</button>}
          </div>
          {error && <p role="alert">{error}</p>}
        </fieldset>
      )}
    </section>
  );
}

/** Evidência congelada pela execução: declaração, proveniência, ordem serial e política efetiva. */
export function InferenceEvidencePanel({ result }: { result: RegressionMethodResult }) {
  const evidence = result.inference_scope;
  if (!evidence) {
    return (
      <section aria-label="Escopo inferencial da execução">
        <h3>Escopo inferencial da execução</h3>
        <p>
          Escopo inferencial não registrado neste resultado histórico; a declaração atual não
          completa a execução anterior.
        </p>
      </section>
    );
  }
  const { selection, serial } = evidence;
  const declaration = selection.provenance.declaration;
  const policy = result.policy_document;
  return (
    <section aria-label="Escopo inferencial da execução">
      <h3>Escopo inferencial da execução</h3>
      <h4>Origem das escolhas</h4>
      <p>{selectionLabel[declaration.kind]}</p>
      {declaration.kind !== 'unknown' && <p>{declaration.justification}</p>}
      {declaration.kind === 'pre_specified' && (
        <p>Referência prévia: {declaration.sourceReference}</p>
      )}
      {declaration.kind === 'same_sample_material_choice' && (
        <p>Critérios declarados: {declaration.criteria.join('; ')}</p>
      )}
      {selection.provenance.knownSameSampleSelection && (
        <p>
          Há seleção material conhecida na mesma amostra (busca de modelos ou saneamento). Uma
          nova declaração não apaga essa história.
        </p>
      )}
      {selection.reason && <p>{selection.reason}</p>}
      <p>Qualificação estatística não estabelecida pela declaração.</p>
      <h4>Sequência serial</h4>
      <p>{serialLabel[serial.status]}</p>
      {serial.reason && <p>{serial.reason}</p>}
      {serial.orderedElementIds.length > 0 && (
        <p>Ordem publicada: {serial.orderedElementIds.join(' → ')}</p>
      )}
      {serial.spacing !== null && (
        <p>
          Espaçamento publicado:{' '}
          {formatNumeric(serial.spacing, 8)}
        </p>
      )}
      <details>
        <summary>Referências e declarações congeladas</summary>
        <p>
          Contrato de inferência {evidence.contract.version} · {evidence.contract.sha256}
        </p>
        <p>
          Modelo: {selection.provenance.modelHash} · amostra de estimação:{' '}
          {selection.provenance.estimationSampleHash}
        </p>
        {policy && (
          <p>
            Política: {policy.label} · versão {policy.policyVersion} · {policy.policyHash}
          </p>
        )}
        {serial.declaredScope && (
          <p>
            Sequência: {serial.declaredScope.sequence} · chave: {serial.declaredScope.orderingKey}{' '}
            · dependente defasada: {serial.declaredScope.containsLaggedDependent ? 'sim' : 'não'}
          </p>
        )}
      </details>
    </section>
  );
}
