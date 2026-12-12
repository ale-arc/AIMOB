import type { RegressionMethodResult } from '@aimob/contracts';
import { diagnosticOccurrences } from '@aimob/contracts';
import { formatNumeric } from '../../numeric-format';

export function DiagnosticOccurrences({
  result,
  name,
}: {
  result: RegressionMethodResult;
  name: 'outliers' | 'influence';
}) {
  const view = diagnosticOccurrences(result, name);
  if (!view) {
    return <p>Execução anterior à identificação por elemento; reexecute a regressão.</p>;
  }
  if (view.occurrences.length === 0) {
    return <p>Nenhum elemento além do limiar {formatNumeric(view.threshold, 4)}.</p>;
  }
  return (
    <table>
      <thead>
        <tr>
          <th scope="col">Elemento</th>
          <th scope="col">Estatística</th>
          <th scope="col">Limiar</th>
        </tr>
      </thead>
      <tbody>
        {view.occurrences.map(item => (
          <tr key={item.element_id}>
            <th scope="row">{item.element_id}</th>
            <td>{formatNumeric(item.statistic, 4)}</td>
            <td>{formatNumeric(view.threshold, 4)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
