import { useQuery } from '@tanstack/react-query';
import type {
  IncomeCapitalization,
  IncomeCapitalizationValuation,
  IncomeExpense,
  IncomeRecovery,
  RuntimeAppraisal,
  RuntimeDocument,
} from '@aimob/contracts';
import { Fragment, useState } from 'react';
import type { AimobClient } from './api';
import { DecimalField, type Evidence, RateFields, SourceFields } from './IncomeFields';
import {
  admitsRecovery,
  changeExpense,
  expenseKindLabels,
  newExpense,
  newIncomeCapitalization,
  newRecovery,
  payerLabels,
  refusalLabels,
  restoreRecoveries,
  type RetiredRecoveries,
} from './income-capitalization';
import { formatExact, periodLabels, regimeLabels } from './income-schedule';

type Formation = IncomeCapitalization['income'];
type Regime = IncomeCapitalization['monetaryBasis']['regime'];

function ExpenseFields({
  expense,
  evidence,
  onChange,
  onRemove,
}: {
  expense: IncomeExpense;
  evidence: readonly Evidence[];
  onChange: (expense: IncomeExpense) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Despesa ${expense.id}`}>
      <legend>Despesa {expense.id}</legend>
      <label>
        Natureza
        <select
          value={expense.kind}
          onChange={event =>
            onChange({ ...expense, kind: event.target.value as IncomeExpense['kind'] })
          }
        >
          {Object.entries(expenseKindLabels).map(([kind, label]) => (
            <option key={kind} value={kind}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <DecimalField
        label="Valor mensal"
        value={expense.amount}
        onChange={amount => onChange({ ...expense, amount })}
      />
      <label>
        Quem suporta
        <select
          value={expense.payer}
          onChange={event => {
            const payer = event.target.value as IncomeExpense['payer'];
            onChange({
              ...expense,
              payer,
              includedInNetIncome: payer === 'owner' && expense.includedInNetIncome,
            });
          }}
        >
          <option value="owner">{payerLabels.owner}</option>
          <option value="tenant">{payerLabels.tenant}</option>
        </select>
      </label>
      <label>
        <input
          type="checkbox"
          checked={expense.includedInNetIncome}
          disabled={expense.payer === 'tenant'}
          onChange={event => onChange({ ...expense, includedInNetIncome: event.target.checked })}
        />
        Abate a renda líquida do proprietário
      </label>
      <SourceFields
        legend={`Fonte da despesa ${expense.id}`}
        source={expense.source}
        evidence={evidence}
        onChange={source => onChange({ ...expense, source })}
      />
      <button type="button" onClick={onRemove}>
        Retirar despesa {expense.id}
      </button>
    </fieldset>
  );
}

function RecoveryFields({
  recovery,
  expenses,
  evidence,
  onChange,
  onRemove,
}: {
  recovery: IncomeRecovery;
  expenses: readonly IncomeExpense[];
  evidence: readonly Evidence[];
  onChange: (recovery: IncomeRecovery) => void;
  onRemove: () => void;
}) {
  return (
    <fieldset aria-label={`Recuperação ${recovery.id}`}>
      <legend>Recuperação {recovery.id}</legend>
      <label>
        Despesa recuperada
        <select
          value={recovery.expenseId}
          onChange={event => onChange({ ...recovery, expenseId: event.target.value })}
        >
          {expenses.map(expense => (
            <option key={expense.id} value={expense.id}>
              {expense.id}
            </option>
          ))}
        </select>
      </label>
      <DecimalField
        label="Valor mensal recuperado"
        value={recovery.amount}
        onChange={amount => onChange({ ...recovery, amount })}
      />
      <SourceFields
        legend={`Fonte da recuperação ${recovery.id}`}
        source={recovery.source}
        evidence={evidence}
        onChange={source => onChange({ ...recovery, source })}
      />
      <button type="button" onClick={onRemove}>
        Retirar recuperação {recovery.id}
      </button>
    </fieldset>
  );
}

/** Aviso da retirada automática, com a opção de desfazer. */
function RetiredRecoveriesNotice({
  retired,
  onUndo,
}: {
  retired: RetiredRecoveries;
  onUndo: () => void;
}) {
  const { expense, recoveries } = retired;
  return (
    <p role="status" className="runtime-notice">
      A despesa {expense.id} deixou de abater a renda líquida do proprietário. Recuperação retirada:{' '}
      {recoveries.map(item => item.id).join(', ')}.{' '}
      <button type="button" onClick={onUndo}>
        Desfazer a mudança na despesa {expense.id}
      </button>
    </p>
  );
}

type EditorProps = {
  value: IncomeCapitalization | undefined;
  document: RuntimeDocument;
  disabled: boolean;
  onChange: (value: IncomeCapitalization) => void;
  onRemove: () => void;
};

/**
 * Premissas da capitalização direta (R2): formação da renda líquida mensal, demonstração da
 * estabilização e taxa de capitalização. Nada é inferido do cronograma; o núcleo confere tudo ao
 * confirmar a revisão.
 */
export function IncomeCapitalizationEditor({
  value,
  document,
  disabled,
  onChange,
  onRemove,
}: EditorProps) {
  const [retirements, setRetirements] = useState<readonly RetiredRecoveries[]>([]);
  const forget = (expenseId: string) =>
    setRetirements(current => current.filter(item => item.expense.id !== expenseId));
  const evidence = document.evidence ?? [];
  if (!value) {
    return (
      <fieldset disabled={disabled} aria-label="Capitalização da renda">
        <legend>Capitalização direta da renda estabilizada</legend>
        <p>Declare a formação da renda líquida, sua estabilização e a taxa de capitalização.</p>
        <button
          type="button"
          onClick={() => onChange(newIncomeCapitalization(document.baseDate))}
        >
          Declarar capitalização da renda
        </button>
      </fieldset>
    );
  }
  const income = value.income;
  const update = (patch: Partial<IncomeCapitalization>) =>
    onChange({
      ...value,
      ...patch,
      monetaryBasis: { ...value.monetaryBasis, ...patch.monetaryBasis, baseDate: document.baseDate },
    });
  const updateIncome = (patch: Partial<Formation>) => update({ income: { ...income, ...patch } });
  const setRegime = (regime: Regime) =>
    update({
      monetaryBasis: { ...value.monetaryBasis, regime },
      capitalizationRate: { ...value.capitalizationRate, regime },
    });
  const ownerDeducted = income.expenses.filter(admitsRecovery);
  const updateExpense = (next: IncomeExpense) => {
    const { income: changed, retired } = changeExpense(income, next);
    update({ income: changed });
    if (retired) {
      setRetirements(current => [
        ...current.filter(item => item.expense.id !== next.id),
        retired,
      ]);
    }
  };
  // Com outra recuperação já declarada na despesa, desfazer criaria uma segunda, que o núcleo recusa.
  const undoable = (expense: IncomeExpense) =>
    income.recoveries.some(item => item.expenseId === expense.id)
      ? undefined
      : retirements.find(item => item.expense.id === expense.id);
  return (
    <fieldset disabled={disabled} aria-label="Capitalização da renda">
      <legend>Capitalização direta da renda estabilizada</legend>
      <p>Moeda: BRL. Data-base: {value.monetaryBasis.baseDate}. Valores mensais.</p>
      {value.monetaryBasis.baseDate !== document.baseDate && (
        <p role="alert">
          O caso está em {document.baseDate}; a capitalização precisa da mesma data-base.{' '}
          <button type="button" onClick={() => update({})}>
            Adotar a data-base do caso na capitalização
          </button>
        </p>
      )}
      <label>
        Regime da renda e da taxa
        <select
          value={value.monetaryBasis.regime}
          onChange={event => setRegime(event.target.value as Regime)}
        >
          <option value="real">{regimeLabels.real}</option>
          <option value="nominal">{regimeLabels.nominal}</option>
        </select>
      </label>
      <label>
        Aluguel adotado
        <select
          value={income.rentalBasis}
          onChange={event =>
            updateIncome({ rentalBasis: event.target.value as Formation['rentalBasis'] })
          }
        >
          <option value="market">De mercado</option>
          <option value="contract">Contratado</option>
        </select>
      </label>
      <DecimalField
        label="Aluguel bruto mensal"
        value={income.grossMonthlyRent}
        onChange={grossMonthlyRent => updateIncome({ grossMonthlyRent })}
      />
      <SourceFields
        legend="Fonte do aluguel"
        source={income.rentSource}
        evidence={evidence}
        onChange={rentSource => updateIncome({ rentSource })}
      />
      <DecimalField
        label="Vacância (fração do aluguel bruto)"
        value={income.vacancyRate}
        onChange={vacancyRate => updateIncome({ vacancyRate })}
      />
      <SourceFields
        legend="Fonte da vacância"
        source={income.vacancySource}
        evidence={evidence}
        onChange={vacancySource => updateIncome({ vacancySource })}
      />
      <DecimalField
        label="Inadimplência (fração do saldo após a vacância)"
        value={income.defaultRate}
        onChange={defaultRate => updateIncome({ defaultRate })}
      />
      <SourceFields
        legend="Fonte da inadimplência"
        source={income.defaultSource}
        evidence={evidence}
        onChange={defaultSource => updateIncome({ defaultSource })}
      />
      {income.expenses.map((expense, index) => {
        const retired = undoable(expense);
        return (
          <Fragment key={expense.id}>
            <ExpenseFields
              expense={expense}
              evidence={evidence}
              onChange={updateExpense}
              onRemove={() => {
                updateIncome({
                  expenses: income.expenses.filter((_, at) => at !== index),
                  recoveries: income.recoveries.filter(item => item.expenseId !== expense.id),
                });
                forget(expense.id);
              }}
            />
            {retired && (
              <RetiredRecoveriesNotice
                retired={retired}
                onUndo={() => {
                  update({ income: restoreRecoveries(income, retired) });
                  forget(expense.id);
                }}
              />
            )}
          </Fragment>
        );
      })}
      <button
        type="button"
        onClick={() => updateIncome({ expenses: [...income.expenses, newExpense(income.expenses)] })}
      >
        Acrescentar despesa
      </button>
      {income.recoveries.map((recovery, index) => (
        <RecoveryFields
          key={recovery.id}
          recovery={recovery}
          expenses={ownerDeducted}
          evidence={evidence}
          onChange={next =>
            updateIncome({
              recoveries: income.recoveries.map((item, at) => (at === index ? next : item)),
            })
          }
          onRemove={() =>
            updateIncome({ recoveries: income.recoveries.filter((_, at) => at !== index) })
          }
        />
      ))}
      {ownerDeducted.length > 0 && (
        <button
          type="button"
          onClick={() =>
            updateIncome({
              recoveries: [
                ...income.recoveries,
                newRecovery(income.recoveries, ownerDeducted[0]!.id),
              ],
            })
          }
        >
          Acrescentar recuperação
        </button>
      )}
      <SourceFields
        legend="Demonstração da estabilização"
        source={value.stabilization}
        evidence={evidence}
        onChange={stabilization => update({ stabilization })}
      />
      <RateFields
        legend="Taxa de capitalização"
        rate={value.capitalizationRate}
        evidence={evidence}
        onChange={capitalizationRate => update({ capitalizationRate })}
      />
      <button
        type="button"
        onClick={() => {
          setRetirements([]);
          onRemove();
        }}
      >
        Retirar capitalização da renda
      </button>
    </fieldset>
  );
}

const money = (amount: { display2: string }) => formatExact(amount.display2);
const minus = (amount: { display2: string }) =>
  amount.display2 === '0.00' ? money(amount) : `-${money(amount)}`;

/** Capitalização conferida pelo núcleo: formação, base temporal, valor e recusas. */
export function IncomeCapitalizationView({
  valuation,
}: {
  valuation: IncomeCapitalizationValuation;
}) {
  const { formation, temporalBasis, value } = valuation;
  const rate = temporalBasis.rate;
  return (
    <section className="runtime-card" aria-label="Capitalização da renda">
      <h3>Capitalização direta da renda</h3>
      <div className="runtime-table-wrap">
        <table>
          <caption>Formação da renda líquida mensal</caption>
          <tbody>
            <tr>
              <th scope="row">
                Aluguel bruto ({formation.rentalBasis === 'market' ? 'de mercado' : 'contratado'})
              </th>
              <td>{money(formation.grossMonthlyRent)}</td>
            </tr>
            <tr>
              <th scope="row">Vacância ({formatExact(formation.vacancyRate)} do bruto)</th>
              <td>{minus(formation.vacancyLoss)}</td>
            </tr>
            <tr>
              <th scope="row">Inadimplência ({formatExact(formation.defaultRate)} do saldo)</th>
              <td>{minus(formation.defaultLoss)}</td>
            </tr>
            <tr>
              <th scope="row">Renda após perdas</th>
              <td>{money(formation.incomeAfterLosses)}</td>
            </tr>
            {formation.expenses.map(line => (
              <tr key={line.id}>
                <th scope="row">
                  {expenseKindLabels[line.kind]} {line.id} ({payerLabels[line.payer].toLowerCase()}
                  {line.includedInNetIncome ? '' : ', não abate'})
                </th>
                <td>
                  {minus(line.deduction)}
                  {line.recovery.exact !== '0' && ` (recupera ${money(line.recovery)})`}
                </td>
              </tr>
            ))}
            <tr>
              <th scope="row">Renda líquida mensal</th>
              <td>{money(formation.netMonthlyIncome)}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        Taxa de capitalização {formatExact(rate.value)} {periodLabels[rate.period].toLowerCase()} (
        {regimeLabels[rate.regime].toLowerCase()}): renda de {temporalBasis.monthsCapitalized}{' '}
        mês(es), {money(temporalBasis.capitalizedIncome)}, dividida pela taxa.
      </p>
      <p>
        Valor capitalizado: <strong>{formatExact(value.display2)}</strong> (exato{' '}
        {formatExact(value.amount)}
        {value.representation === 'rounded_decimal'
          ? `, aproximado em oito casas com erro de até ${value.absoluteErrorBound}`
          : ''}
        ; razão {value.ratio.numerator} / {value.ratio.denominator}, política {value.ratio.policy}).
      </p>
      <p>
        Estabilização: {valuation.stabilization.state === 'declared' ? 'declarada' : 'pendente'} —{' '}
        {valuation.stabilization.statement}
      </p>
      {valuation.pendingPremises.length > 0 && (
        <p>Premissas pendentes: {valuation.pendingPremises.join(', ')}.</p>
      )}
      <div role="list" aria-label="Recusas de adoção">
        {valuation.refusals.map(refusal => (
          <p role="listitem" key={refusal}>
            Não adotável: {refusalLabels[refusal]}.
          </p>
        ))}
      </div>
    </section>
  );
}

/** Consulta explícita da capitalização da revisão confirmada; nada é gravado. */
export function IncomeCapitalizationRead({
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
    queryKey: ['income-capitalization', appraisal.id, appraisal.revision],
    queryFn: () => client.incomeCapitalization(appraisal.id, appraisal.revision),
    enabled: requested,
    retry: false,
  });
  if (!appraisal.document.incomeCapitalization) return null;
  return (
    <>
      <button
        type="button"
        disabled={query.isFetching}
        onClick={() => (requested ? void query.refetch() : setRequested(true))}
      >
        Capitalizar a renda da revisão {appraisal.revision}
      </button>
      {dirty && <p>Há alterações não confirmadas; a capitalização usa a revisão confirmada.</p>}
      {query.error && <p role="alert">{query.error.message}</p>}
      {query.data && !query.error && <IncomeCapitalizationView valuation={query.data} />}
    </>
  );
}
