/** Leituras do editor de cenários: a diferença para o base e o aviso de cenário desatualizado. */
import type { IncomeScenarioPremises } from '@aimob/contracts';
import { subtractDecimals } from './decimal';
import { dimensionLabels } from './income-scenarios';
import { formatExact, periodLabels } from './income-schedule';
import { RetirementNotice } from './RetirementNotice';
import { slotLabel, type Outdated } from './scenario-alignment';
import {
  decimalOf,
  dimensionPremise,
  premiseChanges,
  type PremiseChange,
} from './scenario-premises';

function shown(value: unknown): string {
  if (value === undefined) return 'Ausente';
  const decimal = decimalOf(value);
  if (decimal !== undefined) return formatExact(decimal);
  if (typeof value === 'boolean') return value ? 'Sim' : 'Não';
  return typeof value === 'string' ? value : 'Declarado';
}

/** Valor de um lado, com o período da taxa quando os dois lados o declaram diferente. */
function shownRate(value: unknown, period: unknown): string {
  const label = period === 'monthly' || period === 'annual' ? periodLabels[period] : undefined;
  return label ? `${shown(value)} ${label.toLowerCase()}` : shown(value);
}

function changeBetween({ before, after, periods }: PremiseChange): string {
  const [from, to] = [decimalOf(before), decimalOf(after)];
  if (before === undefined || after === undefined) return 'Não se aplica: só um dos lados a declara';
  if (periods) return 'Não se aplica: períodos diferentes';
  if (from === undefined || to === undefined) return 'Não se aplica: não é valor numérico';
  const difference = subtractDecimals(to, from);
  const increase = difference !== '0' && !difference.startsWith('-');
  return `${increase ? '+' : ''}${formatExact(difference)}`;
}

/** Diferença imediata das premissas em edição para o base, nas dimensões que elas variam. */
export function ScenarioDifferences({
  name,
  base,
  premises,
}: {
  name: string;
  base: IncomeScenarioPremises;
  premises: IncomeScenarioPremises;
}) {
  const changes = premiseChanges(base, premises).filter(change => !change.evidence);
  if (!changes.length) return <p>Nenhuma premissa difere do base.</p>;
  return (
    <div className="runtime-table-wrap">
      <table aria-label={`Diferença para o base: ${name}`}>
        <thead>
          <tr>
            <th scope="col">Dimensão</th>
            <th scope="col">Premissa</th>
            <th scope="col">Base</th>
            <th scope="col">Declarado aqui</th>
            <th scope="col">Diferença</th>
          </tr>
        </thead>
        <tbody>
          {changes.map(change => {
            const premise = dimensionPremise(base.family, change);
            return (
              <tr key={`${change.path}:${change.item ?? ''}`}>
                <td>{premise ? dimensionLabels[premise.dimension] : 'Fora das dimensões'}</td>
                <th scope="row">
                  {[premise?.label ?? change.path, change.item].filter(Boolean).join(' ')}
                </th>
                <td>{shownRate(change.before, change.periods?.before)}</td>
                <td>{shownRate(change.after, change.periods?.after)}</td>
                <td>{changeBetween(change)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** O que o cenário herdou e a família de origem já mudou, agrupado para o aviso. */
function outdatedTopics({ current, readopted }: Outdated): string {
  const topics = premiseChanges(current, readopted).map(change => {
    if (change.evidence) return 'fontes e justificativas';
    if (change.path.includes('/monetaryBasis/') || change.path.endsWith('/regime')) {
      return 'base monetária (confira as taxas e os valores próprios)';
    }
    const premise = dimensionPremise(current.family, change);
    return premise ? dimensionLabels[premise.dimension].toLowerCase() : 'estrutura da declaração';
  });
  return [...new Set(topics)].join(', ');
}

/** Marca do cenário que a família de origem deixou para trás. */
export function OutdatedMark({
  outdated,
  onReadopt,
}: {
  outdated: Outdated;
  onReadopt: () => void;
}) {
  return (
    <p className="runtime-error">
      <strong>Desatualizado. </strong>A família de origem mudou: {outdatedTopics(outdated)}.{' '}
      <button type="button" onClick={onReadopt}>
        Readotar as premissas do base ({slotLabel(outdated.slot)})
      </button>
    </p>
  );
}

/** Aviso geral, com a readoção de todos os cenários afetados de uma vez. */
export function OutdatedNotice({
  outdated,
  onReadopt,
}: {
  outdated: readonly Outdated[];
  onReadopt: () => void;
}) {
  if (!outdated.length) return null;
  return (
    <p role="status" className="runtime-error">
      A família de origem mudou e deixou desatualizado:{' '}
      {outdated.map(item => slotLabel(item.slot)).join(', ')}. Ao readotar o base, o que cada um
      varia permanece, salvo o que dependia de linha ou prazo retirado do base.{' '}
      <button type="button" onClick={onReadopt}>
        Readotar as premissas do base em todos
      </button>
    </p>
  );
}

/** Aviso da readoção feita, com a opção de desfazer. */
export function ReadoptedNotice({ item, onUndo }: { item: Outdated; onUndo: () => void }) {
  const label = slotLabel(item.slot);
  return (
    <RetirementNotice undo={`Desfazer a readoção (${label})`} onUndo={onUndo}>
      Premissas do base readotadas ({label}): {outdatedTopics(item)}.
    </RetirementNotice>
  );
}
