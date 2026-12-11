import { field, isRecord, text, type Json } from './json-read';
import { formatNumeric } from './numeric-format';

/**
 * Classical × robust comparison the framing dossier publishes (open JSON in the contract): one
 * row per coefficient and one for the global significance, with the robust estimator's name.
 * A missing p-value or grade says why; fields this panel does not know stay visible.
 */

const statusLabel: Record<string, string> = {
  agreement: 'Concordância',
  divergence: 'Divergência',
  inconclusive: 'Inconclusiva',
};
const vocabulary: Record<string, string> = {
  statistical_policy_not_normative: 'Política estatística, não normativa',
  conditional_comparison: 'Comparação condicional',
  'p <= maximum_by_grade': 'p ≤ máximo do grau',
  not_established_by_calculation: 'qualificação não estabelecida pelo cálculo',
};
const KNOWN = new Set([
  'estimator',
  'basis',
  'items',
  'status',
  'requires_professional_review',
  'model_status',
  'model_reason',
  'model',
]);
const P_UNPUBLISHED = 'valor-p não publicado pelo motor';
const grades = ['III', 'II', 'I'] as const;

const said = (value: Json, fallback: string) => {
  const raw = text(value);
  return raw ? (vocabulary[raw] ?? raw) : fallback;
};
const status = (value: Json) => {
  const raw = text(value);
  return raw ? (statusLabel[raw] ?? raw) : 'Não publicada';
};
const pValue = (value: Json, reason: string) =>
  typeof value === 'number' ? formatNumeric(value) : `Indisponível: ${reason}`;

function grade(entry: Record<string, Json>, gradeKey: string, pKey: string): string {
  if (!(gradeKey in entry)) return 'Não classificado nesta execução';
  const value = entry[gradeKey];
  if (typeof value === 'string') return value;
  return typeof entry[pKey] === 'number'
    ? 'Sem grau: valor-p acima do máximo do grau I'
    : 'Sem grau: valor-p indisponível';
}

function maximumText(value: Json): string {
  if (!isRecord(value)) return 'Não publicado nesta execução';
  return grades
    .filter(key => typeof value[key] === 'number')
    .map(key => `${key} ≤ ${formatNumeric(value[key] as number)}`)
    .join(' · ');
}

/** Flattened leaves (`a.b.0`) of the fields this panel has no column for. */
function leaves(value: Json, path: string): [string, string][] {
  if (Array.isArray(value)) return value.flatMap((item, index) => leaves(item, `${path}.${index}`));
  if (isRecord(value))
    return Object.entries(value).flatMap(([key, item]) => leaves(item, `${path}.${key}`));
  const shown =
    value === null || value === undefined
      ? 'Indisponível: sem valor publicado'
      : typeof value === 'number'
        ? formatNumeric(value)
        : typeof value === 'boolean'
          ? value
            ? 'sim'
            : 'não'
          : String(value);
  return [[path, shown]];
}

function ComparisonTable({
  caption,
  header,
  estimator,
  rows,
}: {
  caption: string;
  header: string;
  estimator: string | undefined;
  rows: readonly { label: string; entry: Record<string, Json>; reason: string }[];
}) {
  return (
    <div className="runtime-table-wrap">
      <table>
        <caption>{caption}</caption>
        <thead>
          <tr>
            <th scope="col">{header}</th>
            <th scope="col">Valor-p clássico</th>
            <th scope="col">Grau clássico</th>
            <th scope="col">Valor-p robusto{estimator ? ` (${estimator})` : ''}</th>
            <th scope="col">Grau robusto</th>
            <th scope="col">Máximo por grau</th>
            <th scope="col">Situação</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ label, entry, reason }) => (
            <tr key={label}>
              <th scope="row">{label}</th>
              <td>{pValue(entry.classical_p_value, reason)}</td>
              <td>{grade(entry, 'classical_grade', 'classical_p_value')}</td>
              <td>{pValue(entry.robust_p_value, reason)}</td>
              <td>{grade(entry, 'robust_grade', 'robust_p_value')}</td>
              <td>{maximumText(entry.maximum_by_grade)}</td>
              <td>{status(entry.status)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function RobustComparisonTables({ comparison }: { comparison: Json }) {
  if (!isRecord(comparison))
    return <p>Comparação indisponível nesta execução: o motor não a publicou.</p>;
  const estimator = text(field(comparison, 'estimator'));
  const items = (Array.isArray(comparison.items) ? comparison.items : []).filter(isRecord);
  const model = isRecord(comparison.model) ? comparison.model : undefined;
  const modelReason = text(comparison.model_reason) ?? P_UNPUBLISHED;
  const others = Object.entries(comparison)
    .filter(([key]) => !KNOWN.has(key))
    .flatMap(([key, value]) => leaves(value, key));
  return (
    <>
      <p>
        Estimador robusto: {estimator ?? 'não publicado nesta execução'} · base:{' '}
        {said(comparison.basis, 'não publicada')} · Situação geral: {status(comparison.status)} ·{' '}
        {comparison.requires_professional_review === true
          ? 'conferência profissional exigida'
          : 'conferência profissional não marcada pelo motor'}
      </p>
      {items.length ? (
        <ComparisonTable
          caption={`Coeficientes: clássico e ${estimator ?? 'robusto'}`}
          header="Variável"
          estimator={estimator}
          rows={items.map((item, index) => ({
            label: text(item.variable) ?? `Coeficiente ${index + 1}`,
            entry: item,
            reason: P_UNPUBLISHED,
          }))}
        />
      ) : (
        <p>Nenhum coeficiente comparado nesta execução.</p>
      )}
      {(model || 'model_status' in comparison) && (
        <ComparisonTable
          caption={`Significância global: clássica e ${estimator ?? 'robusta'}`}
          header="Leitura"
          estimator={estimator}
          rows={[
            {
              label: 'Modelo',
              entry: model ?? { status: comparison.model_status },
              reason: modelReason,
            },
          ]}
        />
      )}
      {model && (
        <p>
          {said(model.classification, 'Classificação não publicada')} (
          {said(model.comparison, 'regra não publicada')});{' '}
          {said(model.qualification, 'qualificação não publicada')}.
        </p>
      )}
      {others.length > 0 && (
        <div className="runtime-table-wrap">
          <table>
            <caption>Outros campos publicados</caption>
            <tbody>
              {others.map(([path, value]) => (
                <tr key={path}>
                  <th scope="row">{path}</th>
                  <td>{value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
