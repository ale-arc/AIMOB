import {
  defaultModelSearch,
  defaultSearchTransforms,
  type ModelSearchRankingCriterion,
  type RuntimeModelSearch,
} from '@aimob/contracts';
import { runtimeTransforms as transforms } from './transform-labels';

type Variable = { key: string; label: string };

type Props = {
  value: RuntimeModelSearch | undefined;
  dependentTransformation: string;
  regressors: readonly Variable[];
  disabled: boolean;
  onChange: (value: RuntimeModelSearch) => void;
  onRemove: () => void;
};

const criteria: { key: ModelSearchRankingCriterion; label: string }[] = [
  { key: 'aicc', label: 'AICc (na escala original entre escalas de Y)' },
  { key: 'adjusted_r_squared', label: 'R² ajustado (uma escala de Y)' },
  { key: 'f_statistic', label: 'F (uma escala de Y)' },
];

/** Alterna `key` na lista, preservando a ordem do catálogo. */
function toggled(list: readonly string[], key: string): string[] {
  const next = list.includes(key) ? list.filter(item => item !== key) : [...list, key];
  return transforms.map(t => t.key).filter(item => next.includes(item));
}

/**
 * Busca de modelos declarada no rascunho: escalas de Y, transformações por regressora,
 * orçamento, máximo de regressoras, mesa e critério. Sem declaração, o núcleo usa os padrões
 * históricos; as recusas que dependem da amostra vêm do núcleo ao executar.
 */
export function ModelSearchConfigEditor(props: Props) {
  const { value, regressors } = props;
  if (!value) {
    return (
      <fieldset disabled={props.disabled} aria-label="Configuração da busca de modelos">
        <legend>Busca de modelos</legend>
        <p>
          Padrões: escala de Y do modelo, transformações {defaultSearchTransforms.join(', ')} em
          todas as regressoras, orçamento de 100 ajustes, até 5 regressoras, mesa de 10, ordem
          por AICc.
        </p>
        <button
          onClick={() =>
            props.onChange(
              defaultModelSearch(
                props.dependentTransformation,
                regressors.map(variable => variable.key),
              ),
            )
          }
        >
          Configurar a busca
        </button>
      </fieldset>
    );
  }
  // O editor só grava as regressoras do modelo; entradas antigas saem na primeira alteração.
  const byVariable = Object.fromEntries(
    regressors.map(variable => [
      variable.key,
      value.transformsByVariable[variable.key] ?? [...defaultSearchTransforms],
    ]),
  );
  const update = (patch: Partial<RuntimeModelSearch>) =>
    props.onChange({ ...value, transformsByVariable: byVariable, ...patch });
  const integer = (text: string) => Math.trunc(Number(text));
  const singleScale = value.dependentTransformations.length === 1;
  return (
    <fieldset disabled={props.disabled} aria-label="Configuração da busca de modelos">
      <legend>Busca de modelos</legend>
      <fieldset aria-label="Escalas de Y buscadas">
        <legend>Escalas de Y buscadas</legend>
        {transforms.map(t => (
          <label key={t.key}>
            <input
              type="checkbox"
              checked={value.dependentTransformations.includes(t.key)}
              onChange={() => {
                const scales = toggled(value.dependentTransformations, t.key);
                update({
                  dependentTransformations: scales,
                  ...(scales.length > 1 ? { rankingCriterion: 'aicc' as const } : {}),
                });
              }}
            />
            {t.label}
          </label>
        ))}
      </fieldset>
      {regressors.map(variable => (
        <fieldset key={variable.key} aria-label={`Transformações de ${variable.label}`}>
          <legend>Transformações de {variable.label}</legend>
          {transforms.map(t => (
            <label key={t.key}>
              <input
                type="checkbox"
                checked={byVariable[variable.key]!.includes(t.key)}
                onChange={() =>
                  update({
                    transformsByVariable: {
                      ...byVariable,
                      [variable.key]: toggled(byVariable[variable.key]!, t.key),
                    },
                  })
                }
              />
              {t.label}
            </label>
          ))}
        </fieldset>
      ))}
      <div className="runtime-form-grid">
        <label>
          Orçamento (ajustes)
          <input
            type="number"
            min={1}
            max={10000}
            value={value.budget}
            onChange={e => update({ budget: integer(e.target.value) })}
          />
        </label>
        <label>
          Máximo de regressoras
          <input
            type="number"
            min={1}
            max={5}
            value={value.maximumVariables}
            onChange={e => update({ maximumVariables: integer(e.target.value) })}
          />
        </label>
        <label>
          Tamanho da mesa
          <input
            type="number"
            min={1}
            max={50}
            value={value.resultLimit}
            onChange={e => update({ resultLimit: integer(e.target.value) })}
          />
        </label>
        <label>
          Critério de ordenação
          <select
            value={value.rankingCriterion}
            onChange={e =>
              update({ rankingCriterion: e.target.value as ModelSearchRankingCriterion })
            }
          >
            {criteria.map(c => (
              <option key={c.key} value={c.key} disabled={c.key !== 'aicc' && !singleScale}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      {!singleScale && (
        <p>
          Com mais de uma escala de Y, a mesa é ordenada pelo AICc devolvido à escala original;
          o orçamento é repartido entre as escalas.
        </p>
      )}
      <button onClick={props.onRemove}>Voltar aos padrões</button>
    </fieldset>
  );
}
