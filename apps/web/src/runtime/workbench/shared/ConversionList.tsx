import type { RuntimeDocument, RuntimeExecution } from '@aimob/contracts';
import { displayDigits } from './format';
import { formatNumeric } from '../../numeric-format';

/** Valor complementar (total ou unitário) derivado pela variável-base, com a memória. */
export function ConversionList({
  document,
  conversions,
}: {
  document: RuntimeDocument;
  conversions: RuntimeExecution['conversions'];
}) {
  if (!conversions?.length) return null;
  const digits = displayDigits(document.dependent);
  return (
    <>
      <h3>Valor derivado pela variável-base</h3>
      {conversions.map(conversion => {
        const base = document.variables.find(v => v.key === conversion.baseVariable);
        return (
          <div className="runtime-projection" key={conversion.subjectId}>
            <strong>{conversion.designation}</strong>
            <span>
              {conversion.derivedCategory === 'total' ? 'Valor total' : 'Valor unitário'} derivado:{' '}
              {formatNumeric(conversion.derivedValue, digits)}
            </span>
            <small>
              {conversion.formula}: {formatNumeric(conversion.modeledValue, digits)} {conversion.modeledUnit}{' '}
              {conversion.derivedCategory === 'total' ? '×' : '÷'}{' '}
              {formatNumeric(conversion.baseValue, displayDigits(base, 4))} {conversion.baseUnit}. O valor
              adotado continua em {conversion.modeledUnit}.
            </small>
          </div>
        );
      })}
    </>
  );
}
