import { useState, type FormEvent } from 'react';
import type { RuntimeDocument } from '@aimob/contracts';
import type { DocumentPatch } from './document';
import { GroupingsPanel } from './GroupingsPanel';
import { ScaleEditor } from './ScaleEditor';
import {
  addVariable,
  baseCandidates,
  catalogGroups,
  changeDependent,
  dependentPresets,
  dependentValueCount,
  keyFromLabel,
  removeVariable,
  renameKey,
  representationLabel,
  searchCatalog,
  signLabel,
  typologies,
  variableFromEntry,
  type ExpectedSign,
  type Representation,
  type RuntimeVariable,
} from './variable-catalog';

type Change = (patch: DocumentPatch) => void;

const representations = Object.entries(representationLabel) as [Representation, string][];
const signs = Object.entries(signLabel) as [ExpectedSign, string][];
const distributionLabel = { discrete: 'Discreta', continuous: 'Contínua' } as const;
type Distribution = keyof typeof distributionLabel;

/** Grava o campo opcional da variável; vazio tira a chave. */
function withField<K extends 'description' | 'signJustification' | 'distribution' | 'expectedSign' | 'decimals'>(
  variable: RuntimeVariable,
  key: K,
  value: RuntimeVariable[K] | undefined,
): RuntimeVariable {
  const next = { ...variable };
  if (value === undefined || value === '') delete next[key];
  else next[key] = value;
  return next;
}

function describeDerivation(document: RuntimeDocument, variable: RuntimeVariable): string {
  const derivation = variable.derivation;
  if (!derivation) return '';
  const label = (key: string) => document.variables.find(v => v.key === key)?.label ?? key;
  return derivation.kind === 'indicator'
    ? `Derivada: 1 quando ${label(derivation.source)} = ${derivation.category}, 0 nos demais.`
    : `Derivada: ${derivation.factors.map(label).join(' × ')}.`;
}

export function VariablesPanel({
  document,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  disabled: boolean;
  onChange: Change;
}) {
  const used = document.variables.filter(v => document.independentVariables.includes(v.key));
  return (
    <section className="runtime-card runtime-variables">
      <h2>Variáveis do modelo</h2>
      <p className="runtime-variables-lead">
        Escolha o que explica o valor do imóvel. Use o catálogo ou crie a sua: o sistema cuida da
        chave de cada variável.
      </p>
      <DependentPicker document={document} disabled={disabled} onChange={onChange} />
      <DependentBase document={document} disabled={disabled} onChange={onChange} />
      <div className="runtime-variables-layout">
        <div className="runtime-variables-model">
          <h3>
            Regressoras
            <span>
              {document.variables.length} escolhidas, {used.length} no modelo
            </span>
          </h3>
          {document.variables.length === 0 ? (
            <p className="runtime-variables-empty">
              Nenhuma regressora ainda. Escolha no catálogo ou crie uma variável.
            </p>
          ) : (
            <ul className="runtime-variable-list">
              {document.variables.map(variable => (
                <VariableRow
                  key={variable.key}
                  document={document}
                  variable={variable}
                  disabled={disabled}
                  onChange={onChange}
                />
              ))}
            </ul>
          )}
          <CustomVariable document={document} disabled={disabled} onChange={onChange} />
        </div>
        <Catalog document={document} disabled={disabled} onChange={onChange} />
      </div>
      <GroupingsPanel document={document} disabled={disabled} onChange={onChange} />
    </section>
  );
}

/**
 * Categoria de Y e variável-base, declaradas pelo avaliador. Nada vem pré-selecionado: a base
 * nunca é deduzida de chave, rótulo ou unidade.
 */
function DependentBase({
  document,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  disabled: boolean;
  onChange: Change;
}) {
  const candidates = baseCandidates(document);
  const category = document.dependentCategory;
  return (
    <fieldset className="runtime-dependent-base" disabled={disabled}>
      <legend>Categoria e base de {document.dependent.label || 'Y'}</legend>
      <div role="radiogroup" aria-label="Categoria da variável explicada">
        {(
          [
            ['total', 'Valor total do imóvel'],
            ['unit', 'Valor unitário (por unidade da base)'],
          ] as const
        ).map(([value, text]) => (
          <label key={value}>
            <input
              type="radio"
              name="dependent-category"
              checked={category === value}
              onChange={() => onChange({ dependentCategory: value })}
            />
            {text}
          </label>
        ))}
        {category && (
          <button
            type="button"
            className="runtime-link"
            onClick={() => onChange({ dependentCategory: undefined })}
          >
            Não declarar
          </button>
        )}
      </div>
      <label>
        Variável-base
        <select
          value={document.baseVariable ?? ''}
          onChange={e => onChange({ baseVariable: e.target.value || undefined })}
        >
          <option value="">Nenhuma declarada</option>
          {candidates.map(v => (
            <option key={v.key} value={v.key}>
              {v.label}
              {v.unit && ` (${v.unit})`}
            </option>
          ))}
        </select>
      </label>
      {category === 'unit' && !document.baseVariable && (
        <p className="runtime-notice" role="status">
          Com valor unitário, declare a variável-base: sem ela a execução é recusada.
        </p>
      )}
      {category && document.baseVariable && (
        <p className="runtime-variables-lead">
          O resultado mostra o valor {category === 'unit' ? 'total' : 'unitário'} derivado de cada
          avaliando, com a memória da conversão. O valor modelado continua sendo o adotado.
        </p>
      )}
    </fieldset>
  );
}

function DependentPicker({
  document,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  disabled: boolean;
  onChange: Change;
}) {
  const preset = dependentPresets.find(p => p.key === document.dependent.key);
  const [custom, setCustom] = useState(!preset);
  const [pending, setPending] = useState<RuntimeVariable | null>(null);
  const taken = document.variables.map(v => v.key);
  const filled = dependentValueCount(document);
  const choose = (option: RuntimeVariable) => {
    setCustom(false);
    if (option.key === document.dependent.key) return setPending(null);
    // Outro papel de Y: os valores lançados não se convertem, então quem decide é o avaliador.
    if (filled > 0) return setPending(option);
    onChange(changeDependent(document, option));
  };
  return (
    <fieldset className="runtime-dependent" disabled={disabled}>
      <legend>Variável explicada</legend>
      <div className="runtime-dependent-options">
        {dependentPresets.map(option => (
          <button
            type="button"
            key={option.key}
            aria-pressed={!custom && document.dependent.key === option.key}
            onClick={() => choose(option)}
          >
            <strong>{option.label}</strong>
            <span>{option.unit}</span>
          </button>
        ))}
        <button
          type="button"
          aria-pressed={custom}
          onClick={() => {
            setPending(null);
            setCustom(true);
          }}
        >
          <strong>Outra</strong>
          <span>definir</span>
        </button>
      </div>
      {pending && (
        <div className="runtime-notice" role="alert">
          <p>
            {filled} {filled === 1 ? 'elemento da amostra tem' : 'elementos da amostra têm'} valor
            lançado em {document.dependent.label}. Ao trocar, esses valores passam para{' '}
            {pending.label} sem conversão: revise-os depois.
          </p>
          <button
            type="button"
            onClick={() => {
              onChange(changeDependent(document, pending));
              setPending(null);
            }}
          >
            Trocar para {pending.label}
          </button>
          <button type="button" onClick={() => setPending(null)}>
            Manter {document.dependent.label}
          </button>
        </div>
      )}
      {custom && (
        <div className="runtime-dependent-custom">
          <label>
            Nome da variável explicada
            <input
              value={document.dependent.label}
              onChange={e =>
                onChange(
                  changeDependent(document, {
                    ...document.dependent,
                    label: e.target.value,
                    key: keyFromLabel(e.target.value, taken),
                  }),
                )
              }
            />
          </label>
          <label>
            Unidade
            <input
              value={document.dependent.unit}
              onChange={e => onChange({ dependent: { ...document.dependent, unit: e.target.value } })}
            />
          </label>
        </div>
      )}
    </fieldset>
  );
}

function VariableRow({
  document,
  variable,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  variable: RuntimeVariable;
  disabled: boolean;
  onChange: Change;
}) {
  const [open, setOpen] = useState(false);
  const inModel = document.independentVariables.includes(variable.key);
  const isText = variable.representation === 'text';
  const derived = Boolean(variable.derivation);
  const update = (next: RuntimeVariable) =>
    onChange({
      variables: document.variables.map(v => (v.key === variable.key ? next : v)),
      // Texto identifica o dado e nunca é regressora.
      ...(next.representation === 'text' && inModel
        ? { independentVariables: document.independentVariables.filter(k => k !== variable.key) }
        : {}),
    });
  const detailsId = `variable-details-${variable.key}`;
  const metadata = [
    representationLabel[variable.representation] + (variable.unit ? ` em ${variable.unit}` : ''),
    variable.distribution && distributionLabel[variable.distribution],
    variable.decimals !== undefined && `${variable.decimals} casas decimais`,
    variable.expectedSign && `sinal esperado: ${signLabel[variable.expectedSign].toLowerCase()}`,
  ].filter(Boolean);
  return (
    <li className={inModel ? 'runtime-variable in-model' : 'runtime-variable'}>
      <div className="runtime-variable-summary">
        <label className="runtime-switch">
          <input
            type="checkbox"
            disabled={disabled || isText}
            checked={inModel}
            aria-label={`Usar ${variable.label} no modelo`}
            title={isText ? 'Variável de texto não entra no modelo' : undefined}
            onChange={e =>
              onChange({
                independentVariables: e.target.checked
                  ? [...document.independentVariables, variable.key]
                  : document.independentVariables.filter(key => key !== variable.key),
              })
            }
          />
        </label>
        <div className="runtime-variable-name">
          <strong>{variable.label || 'Sem nome'}</strong>
          <span>{metadata.join(' · ')}</span>
          {variable.description && <small>{variable.description}</small>}
          {derived && <small>{describeDerivation(document, variable)}</small>}
        </div>
        <button
          type="button"
          className="runtime-link"
          aria-expanded={open}
          aria-controls={detailsId}
          onClick={() => setOpen(!open)}
        >
          {open ? 'Fechar' : 'Ajustar'}
        </button>
        <button
          type="button"
          className="runtime-link runtime-remove"
          disabled={disabled}
          aria-label={`Remover ${variable.label}`}
          onClick={() => onChange(removeVariable(document, variable.key))}
        >
          Remover
        </button>
      </div>
      {open && (
        <div className="runtime-variable-details" id={detailsId}>
          <div className="runtime-form-grid">
            <label>
              Nome
              <input
                disabled={disabled}
                value={variable.label}
                onChange={e => update({ ...variable, label: e.target.value })}
              />
            </label>
            <label>
              Unidade
              <input
                disabled={disabled}
                value={variable.unit}
                onChange={e => update({ ...variable, unit: e.target.value })}
              />
            </label>
            <label>
              Tipo
              <select
                disabled={disabled || derived}
                value={variable.representation}
                onChange={e =>
                  update({ ...variable, representation: e.target.value as Representation })
                }
              >
                {representations.map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <KeyField document={document} variable={variable} disabled={disabled} onChange={onChange} />
            <label>
              Distribuição
              <select
                disabled={disabled}
                value={variable.distribution ?? ''}
                onChange={e =>
                  update(withField(variable, 'distribution', (e.target.value || undefined) as Distribution | undefined))
                }
              >
                <option value="">Não informada</option>
                {Object.entries(distributionLabel).map(([value, label]) => (
                  <option key={value} value={value}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Casas decimais de exibição
              <input
                disabled={disabled}
                type="number"
                min={0}
                max={10}
                step={1}
                value={variable.decimals ?? ''}
                onChange={e => {
                  const value = e.target.value === '' ? undefined : Number(e.target.value);
                  update(
                    withField(
                      variable,
                      'decimals',
                      value !== undefined && Number.isInteger(value) && value >= 0 && value <= 10
                        ? value
                        : undefined,
                    ),
                  );
                }}
              />
            </label>
          </div>
          <label>
            Descrição
            <textarea
              disabled={disabled}
              value={variable.description ?? ''}
              placeholder="O que a variável mede e como foi levantada"
              onChange={e => update(withField(variable, 'description', e.target.value))}
            />
          </label>
          {!isText && (
            <fieldset className="runtime-research-plan">
              <legend>Plano de pesquisa</legend>
              <label>
                Sinal esperado
                <select
                  disabled={disabled}
                  value={variable.expectedSign ?? ''}
                  onChange={e =>
                    update(withField(variable, 'expectedSign', (e.target.value || undefined) as ExpectedSign | undefined))
                  }
                >
                  <option value="">Não declarado</option>
                  {signs.map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Justificativa do sinal (opcional)
                <input
                  disabled={disabled}
                  value={variable.signJustification ?? ''}
                  onChange={e => update(withField(variable, 'signJustification', e.target.value))}
                />
              </label>
            </fieldset>
          )}
          {!['quantitative', 'text'].includes(variable.representation) && !derived && (
            <ScaleEditor
              scale={variable.scale}
              disabled={disabled}
              onChange={scale => {
                const next = { ...variable };
                if (scale) next.scale = scale;
                else delete next.scale;
                update(next);
              }}
            />
          )}
        </div>
      )}
    </li>
  );
}

/** A chave só aparece aqui, para casar com o cabeçalho de uma planilha existente. */
function KeyField({
  document,
  variable,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  variable: RuntimeVariable;
  disabled: boolean;
  onChange: Change;
}) {
  const [draft, setDraft] = useState(variable.key);
  const [error, setError] = useState('');
  const commit = () => {
    const next = draft.trim();
    if (next === variable.key) return setError('');
    const patch = renameKey(document, variable.key, next);
    if (!patch.variables) {
      setDraft(variable.key);
      setError(next ? `A coluna “${next}” já pertence a outra variável.` : 'Informe o nome da coluna.');
      return;
    }
    setError('');
    onChange(patch);
  };
  return (
    <label>
      Coluna na planilha
      <input
        disabled={disabled}
        value={draft}
        aria-describedby={error ? `${variable.key}-key-error` : undefined}
        onChange={e => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={e => e.key === 'Enter' && commit()}
      />
      {error ? (
        <small className="runtime-field-error" id={`${variable.key}-key-error`}>
          {error}
        </small>
      ) : (
        <small className="runtime-field-hint">Gerada pelo sistema. Altere só para importar.</small>
      )}
    </label>
  );
}

function CustomVariable({
  document,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  disabled: boolean;
  onChange: Change;
}) {
  const [label, setLabel] = useState('');
  const [unit, setUnit] = useState('');
  const [representation, setRepresentation] = useState<Representation>('quantitative');
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const name = label.trim();
    if (!name) return;
    const key = keyFromLabel(name, [document.dependent.key, ...document.variables.map(v => v.key)]);
    onChange(addVariable(document, { key, label: name, unit: unit.trim(), representation }));
    setLabel('');
    setUnit('');
  };
  return (
    <form className="runtime-custom-variable" onSubmit={submit}>
      <h4>Criar variável</h4>
      <div className="runtime-custom-fields">
        <label>
          Nome
          <input
            disabled={disabled}
            placeholder="Ex.: Vista para o mar"
            value={label}
            onChange={e => setLabel(e.target.value)}
          />
        </label>
        <label>
          Tipo
          <select
            disabled={disabled}
            value={representation}
            onChange={e => setRepresentation(e.target.value as Representation)}
          >
            {representations.map(([value, text]) => (
              <option key={value} value={value}>
                {text}
              </option>
            ))}
          </select>
        </label>
        <label>
          Unidade
          <input
            disabled={disabled}
            placeholder="opcional"
            value={unit}
            onChange={e => setUnit(e.target.value)}
          />
        </label>
        <button type="submit" className="primary" disabled={disabled || !label.trim()}>
          Criar variável
        </button>
      </div>
    </form>
  );
}

function Catalog({
  document,
  disabled,
  onChange,
}: {
  document: RuntimeDocument;
  disabled: boolean;
  onChange: Change;
}) {
  const [typologyId, setTypologyId] = useState(typologies[0]?.id ?? '');
  const [query, setQuery] = useState('');
  const typology = typologies.find(t => t.id === typologyId) ?? typologies[0];
  const entries = searchCatalog(typology?.entries ?? [], query);
  const present = new Set(document.variables.map(v => v.key));
  return (
    <aside className="runtime-catalog" aria-label="Catálogo de variáveis">
      <h3>Catálogo</h3>
      <div className="runtime-catalog-typologies" role="group" aria-label="Tipologia">
        {typologies.map(t => (
          <button
            type="button"
            key={t.id}
            aria-pressed={t.id === typology?.id}
            onClick={() => setTypologyId(t.id)}
          >
            {t.label}
          </button>
        ))}
      </div>
      <input
        type="search"
        className="runtime-catalog-search"
        placeholder="Buscar variável"
        aria-label="Buscar variável no catálogo"
        value={query}
        onChange={e => setQuery(e.target.value)}
      />
      {entries.length === 0 && (
        <p className="runtime-variables-empty">
          Nada com esse nome em {typology?.label}. Crie a variável no formulário ao lado.
        </p>
      )}
      {catalogGroups.map(group => {
        const items = entries.filter(item => item.group === group);
        if (items.length === 0) return null;
        return (
          <div key={group} className="runtime-catalog-group">
            <h4>{group}</h4>
            <ul>
              {items.map(item => {
                const added = present.has(item.key);
                return (
                  <li key={item.key}>
                    <button
                      type="button"
                      className={added ? 'runtime-catalog-item added' : 'runtime-catalog-item'}
                      disabled={disabled || added}
                      aria-label={added ? `${item.label} já está no modelo` : `Adicionar ${item.label}`}
                      onClick={() => onChange(addVariable(document, variableFromEntry(item)))}
                    >
                      <span className="runtime-catalog-mark" aria-hidden="true">
                        {added ? '✓' : '+'}
                      </span>
                      <span className="runtime-catalog-text">
                        <strong>{item.label}</strong>
                        <small>{item.hint}</small>
                      </span>
                      <span className="runtime-catalog-type">
                        {representationLabel[item.representation]}
                        {item.unit && <em>{item.unit}</em>}
                      </span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        );
      })}
    </aside>
  );
}
