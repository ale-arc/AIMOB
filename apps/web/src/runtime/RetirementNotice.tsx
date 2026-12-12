import type { ReactNode } from 'react';

/** Aviso de uma mudança em cascata (retirada ou readoção), com a opção de desfazer. */
export function RetirementNotice({
  children,
  undo,
  onUndo,
}: {
  children: ReactNode;
  undo: string;
  onUndo: () => void;
}) {
  return (
    <p role="status" className="runtime-notice">
      {children}{' '}
      <button type="button" onClick={onUndo}>
        {undo}
      </button>
    </p>
  );
}
