import { useEffect } from 'react';
import type { AimobClient, UpdateCheck } from './api';

/** Consulta anunciando uma versão nova: o que o diálogo de atualização mostra. */
export type AnnouncedUpdate = UpdateCheck & { available: NonNullable<UpdateCheck['available']> };

export function isAnnounced(check: UpdateCheck): check is AnnouncedUpdate {
  return check.status === 'available' && check.available !== null;
}

/**
 * Na abertura, consulta o canal de atualização se a preferência desta máquina permitir. Falha em
 * silêncio: sem rede o núcleo devolve `unavailable` e registra no log; o aplicativo segue igual.
 * `onAnnounced` precisa ser estável (um setter de estado), para consultar uma vez por abertura.
 */
export function useStartupUpdateCheck(
  client: AimobClient,
  onAnnounced: (update: AnnouncedUpdate) => void,
) {
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const preferences = await client.getUpdatePreferences();
        if (!preferences.checkOnStartup || cancelled) return;
        const check = await client.checkForUpdate();
        if (!cancelled && isAnnounced(check)) onAnnounced(check);
      } catch {
        // A verificação na abertura nunca interrompe o trabalho.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [client, onAnnounced]);
}
