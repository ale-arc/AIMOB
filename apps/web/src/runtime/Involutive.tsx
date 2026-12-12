import { useQuery } from '@tanstack/react-query';
import type {
  Involutive,
  InvolutiveBudget,
  InvolutiveCharge,
  InvolutivePayment,
  InvolutiveProduct,
  InvolutiveResidual,
  InvolutiveSale,
  InvolutiveValuation,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import type { ReactNode } from 'react';
import { useState } from 'react';
import type { AimobClient } from './api';
import { CapitalizationFields, ExitExpensesFields } from './IncomeDcf';
import { DecimalField, type Evidence, RateFields, SourceFields } from './IncomeFields';
import { dcfRefusalLabels } from './income-dcf';
import { formatExact, nonpositive, pendingSource, periodLabels, regimeLabels } from './income-schedule';
import {
  balanceOf,
  budgetRetirement,
  horizonRetirement,
  type InvolutiveRetirement,
  linkedItems,
  outsideHorizon,
  productRetirement,
  restore,
  retire,
  undoable,
} from './involutive-draft';
import {
  aligned,
  budgetKindLabels,
  involutiveResidualLabels,
  type InvolutiveResidualKind,
  newBudget,
  newCharge,
  newInvolutive,
  newInvolutiveResidual,
  newPayment,
  newProduct,
  newSale,
  unitLabels,
} from './involutive-premises';
import { RetirementNotice } from './RetirementNotice';
import { useRetirements } from './useRetirements';

type Published = InvolutiveValuation['value'];

function MonthField({
  label,
  value,
  horizon,
  onChange,
}: {
  label: string;
  value: number;
  horizon: number;
  onChange: (month: number) => void;
}) {
  const outside = outsideHorizon(value, horizon);
  return (
    <label>
      {label}
      <input
        type="number"
        min={0}
        max={horizon}
        step={1}
        value={value}
        aria-invalid={outside}
        onChange={event => onChange(Number(event.target.value))}
      />
      {outside && <small>Mês fora do horizonte de 0 a {horizon}.</small>}
    </label>
  );
}

/** Leitura imediata do rascunho; o núcleo confere o saldo ao confirmar a revisão. */
function BalanceLine({
  label,
  used,
  declared,
  parts,
  mustMatch,
}: {
  label: string;
  used: string;
  declared: string;
  parts: readonly string[];
  /** O acumulado precisa igualar o declarado; senão, só não pode excedê-lo. */
  mustMatch: boolean;
}) {
  const balance = balanceOf(declared, parts);
  if (!balance) return <p>{label}: indisponível, há valor fora do formato decimal.</p>;
  const { remaining } = balance;
  const excess = remaining.startsWith('-');
  const divergent = excess || (mustMatch && remaining !== '0');
  const difference = excess
    ? `excede em ${formatExact(remaining.slice(1))}`
    : remaining === '0'
      ? 'sem saldo'
      : `${mustMatch ? 'faltam' : 'restam'} ${formatExact(remaining)}`;
  return (
    <p role={divergent ? 'status' : undefined} className={divergent ? 'runtime-error' : undefined}>
      {divergent && <strong>Divergência. </strong>}
      {label}: {formatExact(balance.used)} {used} de {formatExact(balance.declared)}; {difference}.
    </p>
  );
}

/** Aviso do que saiu com o produto, o orçamento ou o horizonte reduzido. */
function InvolutiveRetirementNotice({
  retired,
  onUndo,
}: {
  retired: InvolutiveRetirement;
  onUndo: () => void;
}) {
  const items = linkedItems(retired).join(', ');
  if (retired.cause === 'horizon') {
    return (
      <RetirementNotice undo="Desfazer a retirada das linhas fora do horizonte" onUndo={onUndo}>
        Linhas fora do horizonte retiradas: {items}.
      </RetirementNotice>
    );
  }
  const noun = retired.cause === 'product' ? 'produto' : 'orçamento';
  const item = [...retired.products, ...retired.budgets].map(({ id }) => `${noun} ${id}`).join();
  return (
    <RetirementNotice undo={`Desfazer a retirada do ${item}`} onUndo={onUndo}>
      Retirado o {item}
      {items && `, com ${items}`}.
    </RetirementNotice>
  );
}

/** Lista editável de linhas identificadas, com acréscimo e retirada. */
function Rows<Row extends { id: string }>({
  title,
  noun,
  rows,
  onChange,
  onRetire = row => onChange(rows.filter(item => item !== row)),
  create,
  render,
}: {
  title: string;
  noun: string;
  rows: Row[];
  onChange: (rows: Row[]) => void;
  /** Retirada própria da linha, quando outras dependem dela. */
  onRetire?: (row: Row) => void;
  create: (() => Row) | undefined;
  render: (row: Row, update: (row: Row) => void) => ReactNode;
}) {
  return (
    <fieldset aria-label={title}>
      <legend>{title}</legend>
      {rows.map((row, index) => (
        <fieldset key={row.id} aria-label={`${noun} ${row.id}`}>
          <legend>
            {noun} {row.id}
          </legend>
          {render(row, next => onChange(rows.map((item, at) => (at === index ? next : item))))}
          <button type="button" onClick={() => onRetire(row)}>
            Retirar {noun.toLowerCase()} {row.id}
          </button>
        </fieldset>
      ))}
      <button type="button" disabled={!create} onClick={() => create && onChange([...rows, create()])}>
        Acrescentar {noun.toLowerCase()}
      </button>
    </fieldset>
  );
}

function ProductFields({
  product,
  evidence,
  onChange,
}: {
  product: InvolutiveProduct;
  evidence: readonly Evidence[];
  onChange: (product: InvolutiveProduct) => void;
}) {
  return (
    <>
      <label>
        Designação
        <input
          value={product.designation}
          onChange={event => onChange({ ...product, designation: event.target.value })}
        />
      </label>
      <label>
        Unidade
        <select
          value={product.unit}
          onChange={event =>
            onChange({ ...product, unit: event.target.value as InvolutiveProduct['unit'] })
          }
        >
          {Object.entries(unitLabels).map(([unit, label]) => (
            <option key={unit} value={unit}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <DecimalField
        label="Estoque total"
        value={product.totalQuantity}
        onChange={totalQuantity => onChange({ ...product, totalQuantity })}
      />
      <DecimalField
        label="Preço unitário"
        value={product.unitPrice}
        onChange={unitPrice => onChange({ ...product, unitPrice })}
      />
      <SourceFields
        legend={`Fonte do produto ${product.id}`}
        source={product.source}
        evidence={evidence}
        onChange={source => onChange({ ...product, source })}
      />
    </>
  );
}

function BudgetFields({
  budget,
  evidence,
  onChange,
}: {
  budget: InvolutiveBudget;
  evidence: readonly Evidence[];
  onChange: (budget: InvolutiveBudget) => void;
}) {
  const [scopes, setScopes] = useState(budget.scopeKeys.join(', '));
  return (
    <>
      <label>
        Categoria
        <select
          value={budget.kind}
          onChange={event =>
            onChange({ ...budget, kind: event.target.value as InvolutiveBudget['kind'] })
          }
        >
          {Object.entries(budgetKindLabels).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Descrição
        <input
          value={budget.description}
          onChange={event => onChange({ ...budget, description: event.target.value })}
        />
      </label>
      <label>
        Coberturas, separadas por vírgula (nenhum outro orçamento as repete)
        <input
          value={scopes}
          onChange={event => setScopes(event.target.value)}
          onBlur={() =>
            onChange({
              ...budget,
              scopeKeys: scopes
                .split(',')
                .map(key => key.trim())
                .filter(Boolean),
            })
          }
        />
      </label>
      <DecimalField
        label="Valor orçado"
        value={budget.amount}
        onChange={amount => onChange({ ...budget, amount })}
      />
      <SourceFields
        legend={`Fonte do orçamento ${budget.id}`}
        source={budget.source}
        evidence={evidence}
        onChange={source => onChange({ ...budget, source })}
      />
    </>
  );
}

function Choice({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: readonly { id: string; label: string }[];
  onChange: (id: string) => void;
}) {
  return (
    <label>
      {label}
      <select value={value} onChange={event => onChange(event.target.value)}>
        {options.map(option => (
          <option key={option.id} value={option.id}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

type EditorProps = {
  value: Involutive | undefined;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (value: Involutive) => void;
  onRemove: () => void;
};

/**
 * Método involutivo (R4): aproveitamento hipotético, absorção, desembolsos, residual e encargos de
 * aquisição proporcionais ao terreno. Não há campo de preço do terreno, financiamento ou lucro do
 * empreendedor: o terreno é a incógnita e a remuneração está na taxa. O núcleo confere tudo ao
 * confirmar a revisão.
 */
export function InvolutiveEditor({ value, document, disabled, onChange, onRemove }: EditorProps) {
  const [retirements, recordEmitted] = useRetirements<Involutive, InvolutiveRetirement>(value);
  const evidence = document.evidence ?? [];
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Método involutivo">
        <legend>Método involutivo</legend>
        <p>Declare o aproveitamento hipotético para identificar o valor do terreno.</p>
        <button type="button" onClick={() => onChange(newInvolutive(document.baseDate))}>
          Declarar método involutivo
        </button>
      </fieldset>
    );
  }
  const { project, discountRate } = value;
  const emit = (changed: Involutive, pending = retirements) => {
    const next = aligned(changed, document.baseDate);
    recordEmitted(next, pending);
    onChange(next);
  };
  const update = (patch: Partial<Involutive>) => emit({ ...value, ...patch });
  const withdraw = (retired: InvolutiveRetirement) =>
    emit(retire(value, retired), [...retirements, retired]);
  const notices = (cause: InvolutiveRetirement['cause']) =>
    undoable(value, retirements).map(
      (retired, index) =>
        retired.cause === cause && (
          <InvolutiveRetirementNotice
            key={index}
            retired={retired}
            onUndo={() =>
              emit(
                restore(value, retired),
                retirements.filter(item => item !== retired),
              )
            }
          />
        ),
    );
  // O identificador de um item retirado fica reservado enquanto a retirada se pode desfazer.
  const reserved = {
    products: [...project.products, ...retirements.flatMap(retired => retired.products)],
    budgets: [...project.budgets, ...retirements.flatMap(retired => retired.budgets)],
  };
  const outside = horizonRetirement(value);
  const outsideItems = linkedItems(outside);
  const horizon = value.horizonMonths;
  const regime = value.monetaryBasis.regime;
  const products = project.products.map(item => ({ id: item.id, label: item.designation }));
  const budgets = project.budgets.map(item => ({ id: item.id, label: item.description }));
  const setResidual = (residual: InvolutiveResidual) => update({ residual });
  const residual = value.residual;
  return (
    <fieldset disabled={disabled} aria-label="Método involutivo">
      <legend>Método involutivo</legend>
      <label>
        Horizonte em meses
        <input
          type="number"
          min={1}
          max={1200}
          step={1}
          value={horizon}
          onChange={event => update({ horizonMonths: Number(event.target.value) })}
        />
      </label>
      {outsideItems.length > 0 && (
        <p role="status" className="runtime-error">
          Fora do horizonte de 0 a {horizon}: {outsideItems.join(', ')}.{' '}
          <button type="button" onClick={() => withdraw(outside)}>
            Retirar as linhas fora do horizonte
          </button>
        </p>
      )}
      {notices('horizon')}
      <label>
        Base dos valores
        <select
          value={regime}
          onChange={event =>
            update({
              monetaryBasis: {
                ...value.monetaryBasis,
                regime: event.target.value as Involutive['monetaryBasis']['regime'],
              },
            })
          }
        >
          <option value="real">{regimeLabels.real}</option>
          <option value="nominal">{regimeLabels.nominal}</option>
        </select>
      </label>
      <RateFields
        legend="Taxa de desconto com a remuneração do empreendedor"
        rate={discountRate}
        evidence={evidence}
        onChange={rate => {
          const { nonpositiveJustification, ...plain } = rate;
          update({
            discountRate: nonpositive(rate.value)
              ? {
                  ...plain,
                  nonpositiveJustification:
                    nonpositiveJustification ?? pendingSource('Fundamente a taxa não positiva.'),
                }
              : plain,
          });
        }}
      />
      {discountRate.nonpositiveJustification && (
        <SourceFields
          legend="Fundamentação da taxa de desconto não positiva"
          source={discountRate.nonpositiveJustification}
          evidence={evidence}
          onChange={nonpositiveJustification =>
            update({ discountRate: { ...discountRate, nonpositiveJustification } })
          }
        />
      )}
      <label>
        Aproveitamento hipotético
        <textarea
          value={project.declaration}
          onChange={event => update({ project: { ...project, declaration: event.target.value } })}
        />
      </label>
      <SourceFields
        legend="Fonte do projeto"
        source={project.source}
        evidence={evidence}
        onChange={source => update({ project: { ...project, source } })}
      />
      <Rows<InvolutiveProduct>
        title="Produtos e estoque"
        noun="Produto"
        rows={project.products}
        onChange={rows => update({ project: { ...project, products: rows } })}
        create={() => newProduct(reserved.products)}
        onRetire={row => withdraw(productRetirement(value, row))}
        render={(row, change) => (
          <>
            <ProductFields product={row} evidence={evidence} onChange={change} />
            <BalanceLine
              label="Vendas contra o estoque"
              used="vendidos"
              declared={row.totalQuantity}
              parts={value.sales.filter(sale => sale.productId === row.id).map(sale => sale.quantity)}
              mustMatch={false}
            />
          </>
        )}
      />
      {notices('product')}
      <Rows<InvolutiveBudget>
        title="Orçamentos próprios do projeto"
        noun="Orçamento"
        rows={project.budgets}
        onChange={rows => update({ project: { ...project, budgets: rows } })}
        create={() => newBudget(reserved.budgets)}
        onRetire={row => withdraw(budgetRetirement(value, row))}
        render={(row, change) => (
          <>
            <BudgetFields budget={row} evidence={evidence} onChange={change} />
            <BalanceLine
              label="Desembolsos contra o orçamento"
              used="desembolsados"
              declared={row.amount}
              parts={value.payments
                .filter(payment => payment.budgetId === row.id)
                .map(payment => payment.amount)}
              mustMatch
            />
          </>
        )}
      />
      {notices('budget')}
      <Rows<InvolutiveSale>
        title="Absorção (vendas)"
        noun="Venda"
        rows={value.sales}
        onChange={sales => update({ sales })}
        create={products[0] && (() => newSale(value.sales, products[0]!.id))}
        render={(row, change) => (
          <>
            <MonthField
              label="Mês"
              value={row.month}
              horizon={horizon}
              onChange={month => change({ ...row, month })}
            />
            <Choice
              label="Produto"
              value={row.productId}
              options={products}
              onChange={productId => change({ ...row, productId })}
            />
            <DecimalField
              label="Quantidade"
              value={row.quantity}
              onChange={quantity => change({ ...row, quantity })}
            />
            <SourceFields
              legend={`Fonte da venda ${row.id}`}
              source={row.source}
              evidence={evidence}
              onChange={source => change({ ...row, source })}
            />
          </>
        )}
      />
      <Rows<InvolutivePayment>
        title="Desembolsos dos orçamentos"
        noun="Desembolso"
        rows={value.payments}
        onChange={payments => update({ payments })}
        create={budgets[0] && (() => newPayment(value.payments, budgets[0]!.id))}
        render={(row, change) => (
          <>
            <MonthField
              label="Mês"
              value={row.month}
              horizon={horizon}
              onChange={month => change({ ...row, month })}
            />
            <Choice
              label="Orçamento"
              value={row.budgetId}
              options={budgets}
              onChange={budgetId => change({ ...row, budgetId })}
            />
            <DecimalField
              label="Valor"
              value={row.amount}
              onChange={amount => change({ ...row, amount })}
            />
            <SourceFields
              legend={`Fonte do desembolso ${row.id}`}
              source={row.source}
              evidence={evidence}
              onChange={source => change({ ...row, source })}
            />
          </>
        )}
      />
      <label>
        Encerramento do horizonte
        <select
          value={residual.kind}
          onChange={event =>
            setResidual(
              newInvolutiveResidual(event.target.value as InvolutiveResidualKind, regime),
            )
          }
        >
          {Object.entries(involutiveResidualLabels).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {residual.kind === 'remaining_stock_sale' && (
        <>
          <p>O estoque não vendido até o fim do horizonte é vendido aos preços dos produtos.</p>
          <SourceFields
            legend="Fonte da venda do estoque remanescente"
            source={residual.source}
            evidence={evidence}
            onChange={source => setResidual({ ...residual, source })}
          />
          <ExitExpensesFields
            expenses={residual.exitExpenses}
            evidence={evidence}
            onChange={exitExpenses => setResidual({ ...residual, exitExpenses })}
          />
        </>
      )}
      {residual.kind === 'post_horizon_capitalization' && (
        <>
          <fieldset aria-label="Estoque mantido">
            <legend>Estoque mantido (exatamente os produtos não vendidos)</legend>
            {project.products.map(product => (
              <label key={product.id}>
                <input
                  type="checkbox"
                  checked={residual.retainedProductIds.includes(product.id)}
                  onChange={event =>
                    setResidual({
                      ...residual,
                      retainedProductIds: event.target.checked
                        ? [...residual.retainedProductIds, product.id]
                        : residual.retainedProductIds.filter(id => id !== product.id),
                    })
                  }
                />
                {product.designation}
              </label>
            ))}
          </fieldset>
          <CapitalizationFields
            residual={residual}
            horizon={horizon}
            evidence={evidence}
            onChange={setResidual}
          />
        </>
      )}
      {residual.kind === 'none_justified' && (
        <SourceFields
          legend="Justificativa da ausência de residual"
          source={residual.justification}
          evidence={evidence}
          onChange={justification => setResidual({ ...residual, justification })}
        />
      )}
      <Rows<InvolutiveCharge>
        title="Encargos de aquisição proporcionais ao terreno (αt·V0)"
        noun="Encargo"
        rows={value.acquisitionCharges}
        onChange={acquisitionCharges => update({ acquisitionCharges })}
        create={() => newCharge(value.acquisitionCharges)}
        render={(row, change) => (
          <>
            <MonthField
              label="Mês"
              value={row.month}
              horizon={horizon}
              onChange={month => change({ ...row, month })}
            />
            <DecimalField
              label="Coeficiente α (fração do terreno; 0.03 = 3%)"
              value={row.coefficient}
              onChange={coefficient => change({ ...row, coefficient })}
            />
            <SourceFields
              legend={`Fonte do encargo ${row.id}`}
              source={row.source}
              evidence={evidence}
              onChange={source => change({ ...row, source })}
            />
          </>
        )}
      />
      <button type="button" onClick={onRemove}>
        Retirar método involutivo
      </button>
    </fieldset>
  );
}

const money = (published: Published) => formatExact(published.display2 ?? published.amount);
const exact = (published: Published) =>
  published.representation === 'exact_terminating'
    ? formatExact(published.amount)
    : `${formatExact(published.amount)} (erro até ${published.absoluteErrorBound})`;

function ResidualSummary({ residual }: { residual: InvolutiveValuation['residual'] }) {
  const formation = residual.formation;
  switch (formation.kind) {
    case 'sale':
      return (
        <>
          Estoque remanescente de {formatExact(formation.grossSalePrice.display2)} menos{' '}
          {formatExact(formation.exitExpenseTotal.display2)} de despesas de saída:{' '}
          {formatExact(formation.netSale.display2)}
        </>
      );
    case 'post_horizon_capitalization':
      return (
        <>
          Renda do estoque mantido nos meses {formation.firstMonth} a {formation.lastMonth},{' '}
          {formatExact(formation.annualNetIncome.display2)}, dividida pela taxa de saída{' '}
          {formatExact(formation.exitCapitalizationRate.value)}:{' '}
          {formatExact(formation.capitalized.display2)}
        </>
      );
    case 'none_justified':
      return <>Sem residual: {formation.statement}</>;
  }
}

/** Involutivo conferido pelo núcleo: fluxos, estoque, equação de aquisição e recusas. */
export function InvolutiveView({ valuation }: { valuation: InvolutiveValuation }) {
  const { discountRate, residual, development, acquisition, value } = valuation;
  const declared = discountRate.declared;
  return (
    <section className="runtime-card" aria-label="Método involutivo">
      <h3>Método involutivo</h3>
      <p>
        Taxa de desconto {formatExact(declared.value)} {periodLabels[declared.period].toLowerCase()}{' '}
        ({regimeLabels[declared.regime].toLowerCase()}), com a remuneração do empreendedor:
        equivale a {formatExact(discountRate.effectiveMonthly.amount)} ao mês.
      </p>
      <div className="runtime-table-wrap">
        <table>
          <caption>Fluxos do desenvolvimento</caption>
          <thead>
            <tr>
              <th scope="col">Mês</th>
              <th scope="col">Instante</th>
              <th scope="col">Receitas</th>
              <th scope="col">Desembolsos</th>
              <th scope="col">Fluxo líquido</th>
              <th scope="col">Fator de desconto</th>
              <th scope="col">Valor presente</th>
            </tr>
          </thead>
          <tbody>
            {valuation.periods.map(line => (
              <tr key={line.month}>
                <th scope="row">{line.kind === 'initial' ? 'Data-base' : line.month}</th>
                <td>{line.instant}</td>
                <td>{formatExact(line.revenue.display2)}</td>
                <td>{formatExact(line.payments.display2)}</td>
                <td>{formatExact(line.netCashFlow.display2)}</td>
                <td>{formatExact(line.discountFactor.amount)}</td>
                <td>{money(line.presentValue)}</td>
              </tr>
            ))}
            <tr>
              <th scope="row">Residual</th>
              <td>{residual.instant}</td>
              <td colSpan={3}>
                <ResidualSummary residual={residual} />
              </td>
              <td>{formatExact(residual.discountFactor.amount)}</td>
              <td>{money(residual.presentValue)}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <div className="runtime-table-wrap">
        <table>
          <caption>Estoque no fim do horizonte</caption>
          <thead>
            <tr>
              <th scope="col">Produto</th>
              <th scope="col">Total</th>
              <th scope="col">Vendido</th>
              <th scope="col">Remanescente</th>
            </tr>
          </thead>
          <tbody>
            {valuation.stock.map(item => (
              <tr key={item.productId}>
                <th scope="row">{item.productId}</th>
                <td>{formatExact(item.totalQuantity)}</td>
                <td>{formatExact(item.soldQuantity)}</td>
                <td>{formatExact(item.remainingQuantity)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p>
        Desenvolvimento sem terreno (P): {money(development.presentValue)}, dos fluxos{' '}
        {money(development.flowsPresentValue)} e do residual{' '}
        {money(development.residualPresentValue)}.
      </p>
      {acquisition.charges.length > 0 && (
        <div className="runtime-table-wrap">
          <table>
            <caption>Encargos de aquisição</caption>
            <thead>
              <tr>
                <th scope="col">Encargo</th>
                <th scope="col">Mês</th>
                <th scope="col">α</th>
                <th scope="col">Fator de desconto</th>
                <th scope="col">α·DF</th>
              </tr>
            </thead>
            <tbody>
              {acquisition.charges.map(charge => (
                <tr key={charge.id}>
                  <th scope="row">{charge.id}</th>
                  <td>{charge.month}</td>
                  <td>{formatExact(charge.coefficient)}</td>
                  <td>{formatExact(charge.discountFactor.amount)}</td>
                  <td>{formatExact(charge.weightedCoefficient.amount)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <p>
        {acquisition.equation}, com Σ αt·DFt = {formatExact(acquisition.weightedCoefficientSum.amount)}{' '}
        e denominador {formatExact(acquisition.denominator.amount)}.
      </p>
      <p>
        Valor do terreno (V0): <strong>{money(value)}</strong> (exato {exact(value)}). Encargos
        proporcionais trazidos à data-base: {money(acquisition.chargesPresentValue)}; V0 mais os
        encargos reconciliam {money(acquisition.reconciliation)} = P.
      </p>
      {valuation.pendingPremises.length > 0 && (
        <p>Premissas pendentes: {valuation.pendingPremises.join(', ')}.</p>
      )}
      <div role="list" aria-label="Recusas de adoção do involutivo">
        {valuation.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {dcfRefusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </section>
  );
}

/** Consulta explícita do involutivo da revisão confirmada; nada é gravado. */
export function InvolutiveRead({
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
    queryKey: ['involutive', appraisal.id, appraisal.revision],
    queryFn: () => client.involutive(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.involutive) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Resolver o terreno da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; a resolução usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <InvolutiveView valuation={query.data} />}
    </>
  );
}
