import { useQuery } from '@tanstack/react-query';
import type {
  IncomeDcf,
  IncomeDcfValuation,
  IncomeExitExpense,
  IncomeResidual,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import { useState } from 'react';
import type { AimobClient } from './api';
import { DecimalField, type Evidence, SourceFields } from './IncomeFields';
import {
  dcfRefusalLabels,
  newExitExpense,
  newResidual,
  type ResidualKind,
  residualKindLabels,
  withRegime,
} from './income-dcf';
import { formatExact, periodLabels, regimeLabels } from './income-schedule';
import { sumDisplayed, yearSpans } from './income-years';
import { YearGroupedRows } from './YearGroupedRows';

type Sale = Extract<IncomeResidual, { kind: 'sale' }>;
type Capitalization = Extract<IncomeResidual, { kind: 'post_horizon_capitalization' }>;
type ExitRate = Capitalization['exitCapitalizationRate'];
type Published = IncomeDcfValuation['value'];

function ExitExpenseFields({
  expense,
  evidence,
  onChange,
  onRemove,
}: {
  expense: IncomeExitExpense;
  evidence: readonly Evidence[];
  onChange: (expense: IncomeExitExpense) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Despesa de saída ${expense.id}`}>
      <legend>Despesa de saída {expense.id}</legend>
      <DecimalField
        label="Valor"
        value={expense.amount}
        onChange={amount => onChange({ ...expense, amount })}
      />
      <SourceFields
        legend={`Fonte da despesa de saída ${expense.id}`}
        source={expense.source}
        evidence={evidence}
        onChange={source => onChange({ ...expense, source })}
      />
      <button type="button" onClick={onRemove}>
        Retirar despesa de saída {expense.id}
      </button>
    </fieldset>
  );
}

function SaleFields({
  residual,
  evidence,
  onChange,
}: {
  residual: Sale;
  evidence: readonly Evidence[];
  onChange: (residual: Sale) => void;
}) {
  const expenses = residual.exitExpenses;
  return (
    <>
      <DecimalField
        label="Preço de venda no fim do horizonte"
        value={residual.grossSalePrice}
        onChange={grossSalePrice => onChange({ ...residual, grossSalePrice })}
      />
      <SourceFields
        legend="Fonte do preço de venda"
        source={residual.saleSource}
        evidence={evidence}
        onChange={saleSource => onChange({ ...residual, saleSource })}
      />
      <ExitExpensesFields
        expenses={expenses}
        evidence={evidence}
        onChange={exitExpenses => onChange({ ...residual, exitExpenses })}
      />
    </>
  );
}

/** Despesas de saída discriminadas da venda residual; comum ao DCF e ao involutivo. */
export function ExitExpensesFields({
  expenses,
  evidence,
  onChange,
}: {
  expenses: IncomeExitExpense[];
  evidence: readonly Evidence[];
  onChange: (expenses: IncomeExitExpense[]) => void;
}) {
  return (
    <>
      {expenses.map((expense, index) => (
        <ExitExpenseFields
          key={expense.id}
          expense={expense}
          evidence={evidence}
          onChange={next => onChange(expenses.map((item, at) => (at === index ? next : item)))}
          onRemove={() => onChange(expenses.filter((_, at) => at !== index))}
        />
      ))}
      <button type="button" onClick={() => onChange([...expenses, newExitExpense(expenses)])}>
        Acrescentar despesa de saída
      </button>
    </>
  );
}

/**
 * Taxa de saída, sempre anual. Um rascunho antigo pode trazer taxa mensal: ela aparece como foi
 * declarada e só sai a pedido, com o valor em branco e a fonte pendente, porque a taxa nunca é
 * convertida e a fonte da mensal não sustenta a anual.
 */
function ExitRateFields({
  rate,
  horizon,
  evidence,
  onChange,
}: {
  rate: ExitRate;
  horizon: number;
  evidence: readonly Evidence[];
  onChange: (rate: ExitRate) => void;
}) {
  return (
    <fieldset aria-label="Taxa de capitalização de saída">
      <legend>Taxa de capitalização de saída</legend>
      <p>
        A taxa é anual: a capitalização de saída usa a renda líquida dos 12 meses seguintes ao
        horizonte (meses {horizon + 1} a {horizon + 12}).
      </p>
      {rate.period === 'annual' ? (
        <DecimalField
          label="Taxa efetiva anual (fração; 0.01 = 1%)"
          value={rate.value}
          onChange={value => onChange({ ...rate, value })}
        />
      ) : (
        <>
          <p role="alert">
            O rascunho traz taxa mensal ({rate.value}), recusada ao confirmar: só se aceita taxa
            anual. A mensal não é convertida: ao trocar, o valor fica em branco e a fonte volta a
            pendente.
          </p>
          <button
            type="button"
            onClick={() =>
              onChange({
                ...rate,
                period: 'annual',
                value: '',
                source: { ...rate.source, state: 'pending' },
              })
            }
          >
            Trocar por taxa anual
          </button>
        </>
      )}
      <SourceFields
        legend="Fonte da taxa de capitalização de saída"
        source={rate.source}
        evidence={evidence}
        onChange={source => onChange({ ...rate, source })}
      />
    </fieldset>
  );
}

/** Renda dos 12 meses posteriores a H, estabilização e taxa de saída; comum ao DCF e ao involutivo. */
export function CapitalizationFields<Residual extends Capitalization>({
  residual,
  horizon,
  evidence,
  onChange,
}: {
  residual: Residual;
  horizon: number;
  evidence: readonly Evidence[];
  onChange: (residual: Residual) => void;
}) {
  const [incomeText, setIncomeText] = useState(residual.monthlyNetIncome.join('\n'));
  const count = incomeText.split('\n').filter(line => line.trim()).length;
  return (
    <>
      <label>
        Renda líquida dos meses {horizon + 1} a {horizon + 12}, uma por linha
        <textarea
          value={incomeText}
          onChange={event => setIncomeText(event.target.value)}
          onBlur={() =>
            onChange({
              ...residual,
              monthlyNetIncome: incomeText
                .split('\n')
                .map(line => line.trim())
                .filter(Boolean),
            })
          }
        />
      </label>
      {count !== 12 && (
        <p role="status">{count} mês(es) declarado(s): a capitalização de saída exige 12.</p>
      )}
      <SourceFields
        legend="Fonte da renda posterior ao horizonte"
        source={residual.incomeSource}
        evidence={evidence}
        onChange={incomeSource => onChange({ ...residual, incomeSource })}
      />
      <SourceFields
        legend="Demonstração da estabilização posterior ao horizonte"
        source={residual.stabilization}
        evidence={evidence}
        onChange={stabilization => onChange({ ...residual, stabilization })}
      />
      <ExitRateFields
        rate={residual.exitCapitalizationRate}
        horizon={horizon}
        evidence={evidence}
        onChange={exitCapitalizationRate => onChange({ ...residual, exitCapitalizationRate })}
      />
    </>
  );
}

type EditorProps = {
  value: IncomeDcf | undefined;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (value: IncomeDcf) => void;
  onRemove: () => void;
};

/**
 * Encerramento do fluxo de caixa descontado (R3). Fluxos, horizonte e taxa de desconto são os do
 * cronograma de renda; aqui se declara só uma das três alternativas de residual. O núcleo confere
 * tudo ao confirmar a revisão.
 */
export function IncomeDcfEditor({ value, document, disabled, onChange, onRemove }: EditorProps) {
  const schedule = document.incomeSchedule;
  const evidence = document.evidence ?? [];
  if (!schedule) {
    return (
      <fieldset disabled aria-label="Fluxo de caixa descontado">
        <legend>Fluxo de caixa descontado</legend>
        <p>O DCF desconta o cronograma de renda; declare as premissas de renda primeiro.</p>
      </fieldset>
    );
  }
  const regime = schedule.monetaryBasis.regime;
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Fluxo de caixa descontado">
        <legend>Fluxo de caixa descontado</legend>
        <p>Declare o encerramento do horizonte para descontar o cronograma de renda.</p>
        <button
          type="button"
          onClick={() => onChange({ residual: newResidual('none_justified', regime) })}
        >
          Declarar fluxo de caixa descontado
        </button>
      </fieldset>
    );
  }
  const residual = withRegime(value.residual, regime);
  const update = (next: IncomeResidual) => onChange({ residual: withRegime(next, regime) });
  return (
    <fieldset disabled={disabled} aria-label="Fluxo de caixa descontado">
      <legend>Fluxo de caixa descontado</legend>
      <p>
        Desconta os {schedule.horizonMonths} mês(es) do cronograma pela taxa de desconto dele
        {schedule.discountRate ? '' : ' (ainda não declarada)'}. O residual é realizado no fim do
        horizonte, separado do último fluxo.
      </p>
      <label>
        Encerramento do horizonte
        <select
          value={residual.kind}
          onChange={event => update(newResidual(event.target.value as ResidualKind, regime))}
        >
          {Object.entries(residualKindLabels).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {residual.kind === 'sale' && (
        <SaleFields residual={residual} evidence={evidence} onChange={update} />
      )}
      {residual.kind === 'post_horizon_capitalization' && (
        <CapitalizationFields
          residual={residual}
          horizon={schedule.horizonMonths}
          evidence={evidence}
          onChange={update}
        />
      )}
      {residual.kind === 'none_justified' && (
        <SourceFields
          legend="Justificativa da ausência de residual"
          source={residual.justification}
          evidence={evidence}
          onChange={justification => update({ ...residual, justification })}
        />
      )}
      <button type="button" onClick={onRemove}>
        Retirar fluxo de caixa descontado
      </button>
    </fieldset>
  );
}

const displayed = (published: Published) => published.display2 ?? published.amount;
const money = (published: Published) => formatExact(displayed(published));
const exact = (published: Published) =>
  published.representation === 'exact_terminating'
    ? formatExact(published.amount)
    : `${formatExact(published.amount)} (erro até ${published.absoluteErrorBound})`;

function ResidualSummary({ residual }: { residual: IncomeDcfValuation['residual'] }) {
  const formation = residual.formation;
  switch (formation.kind) {
    case 'sale':
      return (
        <>
          Venda de {formatExact(formation.grossSalePrice.display2)} menos{' '}
          {formatExact(formation.exitExpenseTotal.display2)} de despesas de saída:{' '}
          {formatExact(formation.netSale.display2)}
        </>
      );
    case 'post_horizon_capitalization':
      return (
        <>
          Renda líquida dos meses {formation.firstMonth} a {formation.lastMonth},{' '}
          {formatExact(formation.annualNetIncome.display2)}, dividida pela taxa de saída{' '}
          {formatExact(formation.exitCapitalizationRate.value)}{' '}
          {periodLabels[formation.exitCapitalizationRate.period].toLowerCase()}:{' '}
          {formatExact(formation.capitalized.display2)}
        </>
      );
    case 'none_justified':
      return <>Sem residual: {formation.statement}</>;
  }
}

/**
 * Anos do DCF com os totais das linhas mensais apresentadas. O núcleo não publica total anual de
 * valor presente, e os valores presentes são arredondados; somar o que a tela mostra faz o total
 * bater com os meses abertos. O fator de desconto não se soma.
 */
const discountedYears = ({ horizonMonths, periods }: IncomeDcfValuation) =>
  yearSpans(horizonMonths).map(span => {
    const lines = periods.filter(
      ({ month }) => month >= span.firstMonth && month <= span.lastMonth,
    );
    return {
      ...span,
      cashFlow: sumDisplayed(lines.map(line => line.cashFlow.display2)),
      presentValue: sumDisplayed(lines.map(line => displayed(line.presentValue))),
    };
  });

/** DCF conferido pelo núcleo: taxa, fluxos descontados, residual, reconciliação e recusas. */
export function IncomeDcfView({ valuation }: { valuation: IncomeDcfValuation }) {
  const { discountRate, residual, reconciliation, value } = valuation;
  const declared = discountRate.declared;
  return (
    <section className="runtime-card" aria-label="Fluxo de caixa descontado">
      <h3>Fluxo de caixa descontado</h3>
      <p>
        Taxa de desconto {formatExact(declared.value)} {periodLabels[declared.period].toLowerCase()}{' '}
        ({regimeLabels[declared.regime].toLowerCase()}): equivale a{' '}
        {formatExact(discountRate.effectiveMonthly.amount)} ao mês e{' '}
        {formatExact(discountRate.effectiveAnnual.amount)} ao ano
        {discountRate.conversion === 'algebraic_root_bracket'
          ? ', pela raiz duodécima cercada em 80 casas'
          : ''}
        .
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Fluxos descontados</caption>
          <thead>
            <tr>
              <th scope="col">Ano e mês</th>
              <th scope="col">Instante</th>
              <th scope="col">Fluxo</th>
              <th scope="col">Fator de desconto</th>
              <th scope="col">Valor presente</th>
            </tr>
          </thead>
          <tbody>
            <YearGroupedRows
              years={discountedYears(valuation)}
              periods={valuation.periods}
              yearCells={year => (
                <>
                  <td>Total do ano</td>
                  <td>{formatExact(year.cashFlow)}</td>
                  <td>Não se soma</td>
                  <td>{formatExact(year.presentValue)}</td>
                </>
              )}
              periodCells={line => (
                <>
                  <td>{line.instant}</td>
                  <td>{formatExact(line.cashFlow.display2)}</td>
                  <td>{formatExact(line.discountFactor.amount)}</td>
                  <td>{money(line.presentValue)}</td>
                </>
              )}
            />
            <tr>
              <th scope="row">Residual</th>
              <td>{residual.instant}</td>
              <td>
                <ResidualSummary residual={residual} />
              </td>
              <td>{formatExact(residual.discountFactor.amount)}</td>
              <td>{money(residual.presentValue)}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        O total do ano soma as linhas mensais apresentadas, em duas casas, e pode diferir em centavos
        da consolidação anual do cronograma, que arredonda a soma exata.
      </p>
      <p>
        Valor descontado: <strong>{money(value)}</strong> (exato {exact(value)}). Fluxos{' '}
        {money(reconciliation.flowsPresentValue)} e residual{' '}
        {money(reconciliation.residualPresentValue)}; a soma das linhas apresentadas é{' '}
        {formatExact(reconciliation.sumOfDisplayedLines)}, com ajuste de arredondamento de{' '}
        {formatExact(reconciliation.displayRoundingAdjustment)}.
      </p>
      {valuation.pendingPremises.length > 0 && (
        <p>Premissas pendentes: {valuation.pendingPremises.join(', ')}.</p>
      )}
      <div role="list" aria-label="Recusas de adoção do DCF">
        {valuation.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {dcfRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </section>
  );
}

/** Consulta explícita do DCF da revisão confirmada; nada é gravado. */
export function IncomeDcfRead({
  client,
  appraisal,
  dirty,
}: {
  client: AimobClient;
  appraisal: RuntimeAppraisal;
  dirty: boolean;
}) {
  const [requested, setRequested] = useState(false);
  const query = useQuery({
    queryKey: ['income-dcf', appraisal.id, appraisal.revision],
    queryFn: () => client.incomeDcf(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.incomeDcf) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Descontar o fluxo da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; o desconto usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <IncomeDcfView valuation={query.data} />}
    </>
  );
}
