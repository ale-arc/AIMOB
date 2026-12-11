import {
  CartesianGrid,
  LabelList,
  ReferenceLine,
  Scatter,
  ScatterChart,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { formatNumeric } from './numeric-format';

export interface ElementPoint {
  element_id: string;
  x: number;
  y: number;
}

export type Guide =
  | { kind: 'horizontal'; y: number; label?: string }
  | { kind: 'diagonal' };

const pointId = (point: unknown): string | undefined => {
  if (typeof point !== 'object' || point === null) return undefined;
  const record = point as { element_id?: unknown; payload?: { element_id?: unknown } };
  const id = record.payload?.element_id ?? record.element_id;
  return typeof id === 'string' ? id : undefined;
};

const format = (value: unknown) =>
  typeof value === 'number'
    ? formatNumeric(value, 4)
    : String(value);

/**
 * Dispersão com cada ponto rotulado pelo ID do elemento. Clicar no ponto seleciona o elemento.
 * Os dados chegam prontos do motor; aqui só se desenha e formata.
 */
export function ElementScatter({
  title,
  points,
  xLabel,
  yLabel,
  guides = [],
  selected,
  onSelect,
}: {
  title: string;
  points: readonly ElementPoint[];
  xLabel: string;
  yLabel: string;
  guides?: readonly Guide[];
  selected: string | null;
  onSelect: (elementId: string) => void;
}) {
  const values = points.flatMap(point => [point.x, point.y]);
  const low = Math.min(...values);
  const high = Math.max(...values);
  const highlighted = points.filter(point => point.element_id === selected);
  const click = (point: unknown) => {
    const id = pointId(point);
    if (id) onSelect(id);
  };
  return (
    <figure className="runtime-element-chart" aria-label={title}>
      <figcaption>{title}</figcaption>
      <ScatterChart width={460} height={300} margin={{ top: 12, right: 16, bottom: 28, left: 8 }}>
        <CartesianGrid strokeDasharray="3 3" />
        <XAxis
          type="number"
          dataKey="x"
          name={xLabel}
          domain={['auto', 'auto']}
          tickFormatter={format}
          label={{ value: xLabel, position: 'insideBottom', offset: -16 }}
        />
        <YAxis
          type="number"
          dataKey="y"
          name={yLabel}
          domain={['auto', 'auto']}
          tickFormatter={format}
          label={{ value: yLabel, angle: -90, position: 'insideLeft' }}
        />
        <Tooltip formatter={format} />
        {guides.map((guide, index) =>
          guide.kind === 'horizontal' ? (
            <ReferenceLine
              key={index}
              y={guide.y}
              stroke="#b45309"
              strokeDasharray="4 4"
              ifOverflow="extendDomain"
              {...(guide.label ? { label: guide.label } : {})}
            />
          ) : (
            <ReferenceLine
              key={index}
              segment={[
                { x: low, y: low },
                { x: high, y: high },
              ]}
              stroke="#64748b"
              ifOverflow="extendDomain"
            />
          ),
        )}
        <Scatter
          name={title}
          data={[...points]}
          fill="#087a6b"
          onClick={click}
          cursor="pointer"
          isAnimationActive={false}
        >
          <LabelList dataKey="element_id" position="top" fontSize={10} />
        </Scatter>
        {highlighted.length > 0 && (
          <Scatter
            name="Selecionado"
            data={highlighted}
            fill="#c2410c"
            shape="diamond"
            isAnimationActive={false}
          />
        )}
      </ScatterChart>
    </figure>
  );
}
