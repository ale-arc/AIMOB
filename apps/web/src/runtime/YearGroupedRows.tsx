import { type ReactNode, useState } from 'react';
import { monthsOf, type YearSpan } from './income-years';

type Instant = { month: number };
type RenderCells<Item> = (item: Item) => ReactNode;

function YearRows<Year extends YearSpan, Period extends Instant>({
  year,
  periods,
  yearCells,
  periodCells,
}: {
  year: Year;
  periods: readonly Period[];
  yearCells: RenderCells<Year>;
  periodCells: RenderCells<Period>;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <tr>
        <th scope="row">
          <button
            type="button"
            className="runtime-link runtime-year-toggle"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            Ano {year.year}: meses {year.firstMonth} a {year.lastMonth}
            {year.complete ? '' : ' (parcial)'}
          </button>
        </th>
        {yearCells(year)}
      </tr>
      {open &&
        monthsOf(year, periods).map(period => (
          <tr key={period.month}>
            <th scope="row" className="runtime-row-header">
              {period.month}
            </th>
            {periodCells(period)}
          </tr>
        ))}
    </>
  );
}

/**
 * Linhas mensais de uma tabela de fluxos da renda, agrupadas por ano e recolhidas: os meses de um
 * ano só são montados enquanto ele está aberto, porque o horizonte chega a 1200 meses. O período
 * zero não pertence a ano nenhum e fica em linha própria, sempre visível. `yearCells` e
 * `periodCells` devolvem os `td` que seguem o cabeçalho da linha.
 */
export function YearGroupedRows<Year extends YearSpan, Period extends Instant>({
  years,
  periods,
  yearCells,
  periodCells,
}: {
  years: readonly Year[];
  periods: readonly Period[];
  yearCells: RenderCells<Year>;
  periodCells: RenderCells<Period>;
}) {
  const initial = periods.find(({ month }) => month === 0);
  return (
    <>
      {initial && (
        <tr>
          <th scope="row">Inicial</th>
          {periodCells(initial)}
        </tr>
      )}
      {years.map(year => (
        <YearRows
          key={year.year}
          year={year}
          periods={periods}
          yearCells={yearCells}
          periodCells={periodCells}
        />
      ))}
    </>
  );
}
