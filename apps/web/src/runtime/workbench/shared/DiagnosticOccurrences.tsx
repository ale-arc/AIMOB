import type { RegressionMethodResult } from '@aimob/contracts';
import { diagnosticOccurrences } from '@aimob/contracts';
import { format } from './format';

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
    return <p>Nenhum elemento além do limiar {format(view.threshold)}.</p>;
  }
  return (
    <table>
      <thead>
        <tr>
          <th>Elemento</th>
          <th>Estatística</th>
          <th>Limiar</th>
        </tr>
      </thead>
      <tbody>
        {view.occurrences.map(item => (
          <tr key={item.element_id}>
            <th scope="row">{item.element_id}</th>
            <td>{format(item.statistic)}</td>
            <td>{format(view.threshold)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
