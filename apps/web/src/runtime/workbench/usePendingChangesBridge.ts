import { useEffect, useLayoutEffect, useRef } from 'react';
import type { PendingChanges } from '../TransitionDialog';

/**
 * Publica o trabalho local ao coordenador de transição. O coordenador recebe um objeto estável
 * que delega à edição mais recente.
 */
export function usePendingChangesBridge(
  localWork: boolean,
  changes: PendingChanges,
  onPendingChanges: ((changes: PendingChanges | null) => void) | undefined,
) {
  const latestChanges = useRef<PendingChanges | null>(null);
  useLayoutEffect(() => {
    latestChanges.current = changes;
  });

  useEffect(() => {
    if (!onPendingChanges) return;
    const current = () => latestChanges.current!;
    onPendingChanges(
      localWork
        ? {
            get canConfirm() {
              return current().canConfirm;
            },
            confirm: () => current().confirm(),
            preserve: () => current().preserve(),
            discard: () => current().discard(),
          }
        : null,
    );
  }, [localWork, onPendingChanges]);
  useEffect(() => () => onPendingChanges?.(null), [onPendingChanges]);
}
