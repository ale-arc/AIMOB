import { useState } from 'react';
import type { RuntimeDocument } from '@aimob/contracts';
import type { DocumentPatch } from './document';
import {
  addGrouping,
  addInteraction,
  binaryCoding,
  categoriesOf,
  codingSources,
  groupingsInModel,
  interactionFactors,
  removeGrouping,
} from './variable-catalog';

type Props = { document: RuntimeDocument; disabled: boolean; onChange: (patch: DocumentPatch) => void };

/**
 * Agrupamentos (dicotômicas de uma mesma característica) e interações declaradas. Os valores
 * derivados saem do núcleo na execução; aqui só se declara.
 */
export function GroupingsPanel({ document, disabled, onChange }: Props) {
  const groupings = document.groupings ?? [];
  const interactions = document.variables.filter(v => v.derivation?.kind === 'product');
  const inModel = groupingsInModel(document);
  const label = (key: string) => document.variables.find(v => v.key === key)?.label ?? key;
  return (
    <section className="runtime-groupings" aria-label="Agrupamentos e interações">
      <h3>Agrupamentos e interações</h3>
      <BinaryCoding document={document} disabled={disabled} onChange={onChange} />
      <ManualGrouping document={document} disabled={disabled} onChange={onChange} />
      {groupings.length > 0 && (
        <ul className="runtime-grouping-list">
          {groupings.map(grouping => (
            <li key={grouping.key}>
              <strong>{grouping.label}</strong>
              <span>
                {grouping.members.map(label).join(', ')}
                {grouping.reference && ` · referência: ${grouping.reference}`}
              </span>
              <button
                type="button"
                className="runtime-link runtime-remove"
                disabled={disabled}
                aria-label={`Desfazer agrupamento ${grouping.label}`}
                onClick={() => onChange(removeGrouping(document, grouping.key))}
              >
                Desfazer agrupamento
              </button>
            </li>
          ))}
        </ul>
      )}
      <Interaction document={document} disabled={disabled} onChange={onChange} />
      {interactions.length > 0 && (
        <p className="runtime-variables-lead">
          Interações declaradas: {interactions.map(v => v.label).join('; ')}.
        </p>
      )}
      {(inModel >= 2 || document.interactionVerification) && (
        <div className={inModel >= 2 && !document.interactionVerification?.trim() ? 'runtime-notice' : ''}>
          {inModel >= 2 && (
            <p>
              {inModel} agrupamentos no modelo: registre como as interações entre eles foram
              verificadas (NBR 14653-2, 8.2.1.4.1 f). Enquanto não houver registro, o caso lista a
              pendência "Verificação de interações não registrada".
            </p>
          )}
          <label>
            Verificação de interações (justificativa profissional)
            <textarea
              disabled={disabled}
              value={document.interactionVerification ?? ''}
              onChange={e => onChange({ interactionVerification: e.target.value || undefined })}
            />
          </label>
        </div>
      )}
    </section>
  );
}

function BinaryCoding({ document, disabled, onChange }: Props) {
  const sources = codingSources(document).filter(
    v => !(document.groupings ?? []).some(g => g.source === v.key),
  );
  const [source, setSource] = useState('');
  const [reference, setReference] = useState('');
  const categories = source ? categoriesOf(document, source) : [];
  const ready = categories.length >= 2 && categories.includes(reference);
  return (
    <fieldset className="runtime-binary-coding" disabled={disabled}>
      <legend>Codificação binária</legend>
      <label>
        Variável de origem
        <select
          value={source}
          onChange={e => {
            setSource(e.target.value);
            setReference('');
          }}
        >
          <option value="">Selecione texto ou código</option>
          {sources.map(v => (
            <option key={v.key} value={v.key}>
              {v.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Categoria de referência
        <select value={reference} disabled={!source} onChange={e => setReference(e.target.value)}>
          <option value="">Selecione</option>
          {categories.map(category => (
            <option key={category} value={category}>
              {category}
            </option>
          ))}
        </select>
      </label>
      {source && categories.length < 2 && (
        <p className="runtime-variables-lead">Lance ao menos duas categorias na amostra.</p>
      )}
      {ready && (
        <p className="runtime-variables-lead">
          {categories.length} categorias geram {categories.length - 1} dicotômicas derivadas.
        </p>
      )}
      <button
        type="button"
        disabled={!ready}
        onClick={() => {
          onChange(binaryCoding(document, source, reference));
          setSource('');
          setReference('');
        }}
      >
        Gerar dicotômicas
      </button>
    </fieldset>
  );
}

function ManualGrouping({ document, disabled, onChange }: Props) {
  const grouped = new Set((document.groupings ?? []).flatMap(g => g.members));
  const free = document.variables.filter(
    v => v.representation === 'dichotomous' && !grouped.has(v.key),
  );
  const [name, setName] = useState('');
  const [members, setMembers] = useState<string[]>([]);
  if (free.length === 0) return null;
  return (
    <fieldset className="runtime-manual-grouping" disabled={disabled}>
      <legend>Agrupar dicotômicas existentes</legend>
      <label>
        Nome do agrupamento
        <input value={name} onChange={e => setName(e.target.value)} placeholder="Ex.: Padrão" />
      </label>
      {free.map(v => (
        <label key={v.key}>
          <input
            type="checkbox"
            checked={members.includes(v.key)}
            onChange={e =>
              setMembers(e.target.checked ? [...members, v.key] : members.filter(m => m !== v.key))
            }
          />
          {v.label}
        </label>
      ))}
      <button
        type="button"
        disabled={!name.trim() || members.length === 0}
        onClick={() => {
          onChange(addGrouping(document, name, members));
          setName('');
          setMembers([]);
        }}
      >
        Criar agrupamento
      </button>
    </fieldset>
  );
}

function Interaction({ document, disabled, onChange }: Props) {
  const factors = interactionFactors(document);
  const [first, setFirst] = useState('');
  const [second, setSecond] = useState('');
  if (factors.length < 2) return null;
  const select = (value: string, set: (key: string) => void, text: string) => (
    <label>
      {text}
      <select value={value} onChange={e => set(e.target.value)}>
        <option value="">Selecione</option>
        {factors.map(v => (
          <option key={v.key} value={v.key}>
            {v.label}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <fieldset className="runtime-interaction" disabled={disabled}>
      <legend>Declarar interação</legend>
      {select(first, setFirst, 'Primeira variável')}
      {select(second, setSecond, 'Segunda variável')}
      <button
        type="button"
        disabled={!first || !second || first === second}
        onClick={() => {
          onChange(addInteraction(document, first, second));
          setFirst('');
          setSecond('');
        }}
      >
        Declarar interação
      </button>
    </fieldset>
  );
}
