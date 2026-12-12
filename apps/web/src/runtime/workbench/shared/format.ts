/** Casas decimais de exibição declaradas no cadastro; os valores gravados não mudam. */
export const displayDigits = (variable: { decimals?: number } | undefined, fallback = 2) =>
  variable?.decimals ?? fallback;
