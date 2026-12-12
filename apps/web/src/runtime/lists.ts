/** Edição imutável de listas do documento pela posição. */
export const replaceAt = <T>(items: readonly T[], index: number, next: T) =>
  items.map((item, at) => (at === index ? next : item));
export const withoutAt = <T>(items: readonly T[], index: number) => items.filter((_, at) => at !== index);
