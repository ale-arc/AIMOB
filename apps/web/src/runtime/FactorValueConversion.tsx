import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type {
  FactorMeanIntervalResult,
  FactorValueConversion as Conversion,
  RuntimeExecution,
} from '@aimob/contracts';
import type { AimobClient } from '../client/types';
import { frozenSourceMismatch } from './factor-frozen-source';
import { formatNumeric } from './numeric-format';

type Components = Conversion['converted'];

function numeric(component: Components['center']) {
  return component.state === 'computed'
    ? formatNumeric(component.value, 8)
    : `Indisponível: ${component.reason}`;
}

function interval(component: Components['profileBand']) {
  return component.state === 'computed' && component.lower !== null && component.upper !== null
    ? `[${formatNumeric(component.lower, 8)}; ${formatNumeric(component.upper, 8)}]`
    : `Indisponível: ${component.reason ?? 'motivo não publicado'}`;
}

const stateLabels: Record<Conversion['state'], string> = {
  computed_limited: 'Conversão calculada como evidência limitada',
  partial: 'Conversão parcialmente disponível',
  unavailable: 'Conversão indisponível',
};

const rows: [keyof Components, string, 'number' | 'interval'][] = [
  ['center', 'Média C', 'number'],
  ['halfWidth', 'Semiamplitude h', 'number'],
  ['candidateInterval', 'IC80 candidato I', 'interval'],
  ['profileBand', 'Campo B', 'interval'],
  ['intersection', 'Interseção I∩B', 'interval'],
];

/** Consulta explícita da conversão de magnitude da execução IC80 selada; nada é gravado. */
export function FactorValueConversionRead({
  client,
  execution,
  result,
}: {
  client: AimobClient;
  execution: RuntimeExecution;
  result: FactorMeanIntervalResult;
}) {
  const [requested, setRequested] = useState(false);
  const conversion = useQuery({
    queryKey: ['factor-value-conversion', execution.id, execution.resultHash],
    enabled: requested,
    retry: false,
    queryFn: async () => {
      const value = await client.factorValueConversion(execution.id);
      if (frozenSourceMismatch(value.source, execution, result)) {
        throw new Error('Conversão diverge da execução congelada escolhida.');
      }
      return value;
    },
  });
  return (
    <>
      <button
        disabled={conversion.isFetching}
        onClick={() => (requested ? void conversion.refetch() : setRequested(true))}
      >
        Consultar conversão de magnitude
      </button>
      {conversion.error && <p role="alert">{conversion.error.message}</p>}
      {conversion.data && !conversion.error && (
        <FactorValueConversion conversion={conversion.data} />
      )}
    </>
  );
}

/** Componentes do IC80 na magnitude complementar da mesma referência congelada. */
export function FactorValueConversion({ conversion }: { conversion: Conversion }) {
  const { original, converted, base, target } = conversion;
  const cell = (components: Components, key: keyof Components, kind: 'number' | 'interval') =>
    kind === 'number'
      ? numeric(components[key] as Components['center'])
      : interval(components[key] as Components['profileBand']);
  return (
    <section className="runtime-card" aria-label="Conversão na referência congelada">
      <h3>Conversão na referência congelada</h3>
      <p>
        {stateLabels[conversion.state]}.{' '}
        {target.correspondence === 'unqualified_paradigm'
          ? 'Paradigma com passagem não qualificada.'
          : 'Mesmo imóvel declarado.'}{' '}
        Passagem ao avaliando não realizada.
      </p>
      <p>
        Base congelada: {base.label}, {formatNumeric(base.value, 8)} {base.unit}.{' '}
        {conversion.operation === 'multiply_by_base'
          ? 'Multiplicação pela base.'
          : 'Divisão pela base.'}
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Componentes originais e convertidos</caption>
          <thead>
            <tr>
              <th scope="col">Componente</th>
              <th scope="col">Original ({conversion.originalMagnitude.unit})</th>
              <th scope="col">Convertido ({conversion.complementaryMagnitude.unit})</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(([key, label, kind]) => (
              <tr key={key}>
                <th scope="row">{label}</th>
                <td>{cell(original, key, kind)}</td>
                <td>{cell(converted, key, kind)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p>
        Amplitude relativa do IC original: {numeric(conversion.originalRelativeWidthPercent)}
        {conversion.originalRelativeWidthPercent.state === 'computed' ? '%' : ''}. A conversão
        não herda cobertura nem precisão; adoção pontual e intervalar e conclusão do laudo
        permanecem bloqueadas.
      </p>
      <ul>
        {conversion.limitations.map(reason => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
    </section>
  );
}
