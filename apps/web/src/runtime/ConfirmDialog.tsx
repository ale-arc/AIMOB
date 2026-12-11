import { useId, type ReactNode } from 'react';

/**
 * Modal confirmation for destructive actions. Focus starts on "Cancelar" so that
 * an accidental Enter never confirms; only the explicit confirm button proceeds.
 */
export function ConfirmDialog({
  title,
  confirmLabel,
  busy,
  onConfirm,
  onCancel,
  children,
}: {
  title: string;
  confirmLabel: string;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
  children: ReactNode;
}) {
  const titleId = useId();
  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>{title}</h2>
        {children}
        <div className="runtime-actions">
          <button type="button" autoFocus disabled={busy} onClick={onCancel}>
            Cancelar
          </button>
          <button type="button" className="danger" disabled={busy} onClick={onConfirm}>
            {confirmLabel}
          </button>
        </div>
      </section>
    </div>
  );
}
