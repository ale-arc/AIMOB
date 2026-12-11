export function Brand({ compact = false, inverse = false }: { compact?: boolean; inverse?: boolean }) {
  return (
    <div className={`brand ${compact ? 'brand--compact' : ''} ${inverse ? 'brand--inverse' : ''}`} aria-label="AIMOB">
      <div className="brand__mark" aria-hidden="true"><span /><span /><span /></div>
      {!compact && <div><strong>AIMOB</strong><small>Engenharia de avaliações</small></div>}
    </div>
  );
}
