import { number } from '../../api';

export const format = (value: unknown, digits = 4) => {
  const numeric = number(value);
  return numeric === null
    ? 'Indisponível'
    : numeric.toLocaleString('pt-BR', { maximumFractionDigits: digits });
};

/** Casas decimais de exibição declaradas no cadastro; os valores gravados não mudam. */
export const displayDigits = (variable: { decimals?: number } | undefined, fallback = 2) =>
  variable?.decimals ?? fallback;
