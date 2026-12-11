export const decimal = (value: number | null | undefined, digits = 4) =>
  value == null ? 'Indisponível' : value.toLocaleString('pt-BR', { maximumFractionDigits: digits });

/** Leitura em porcentagem da elasticidade pontual: "+1 % em X → +e % no valor". */
export function elasticityReading(label: string, elasticity: number): string {
  const sign = elasticity > 0 ? '+' : elasticity < 0 ? '−' : '';
  return `+1 % em ${label} → ${sign}${decimal(Math.abs(elasticity))} % no valor`;
}
