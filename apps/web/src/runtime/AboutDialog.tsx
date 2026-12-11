import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';
import type { AimobClient, UpdateCheck } from './api';
import { isAnnounced, type AnnouncedUpdate } from './updates';

const CHECK_OUTCOME: Record<Exclude<UpdateCheck['status'], 'available'>, string> = {
  disabled: 'Esta versão foi gerada sem canal de atualização; atualize pelo instalador.',
  upToDate: 'Você já está na versão mais recente.',
  unavailable: 'Não foi possível consultar atualizações agora. Verifique a conexão e tente de novo.',
};

/** Área "Sobre": versões do aplicativo, do motor de cálculo e do esquema do banco local. */
export function AboutDialog({
  client,
  onClose,
  onUpdateAnnounced,
}: {
  client: AimobClient;
  onClose: () => void;
  onUpdateAnnounced: (update: AnnouncedUpdate) => void;
}) {
  const titleId = useId();
  const queryClient = useQueryClient();
  const [checking, setChecking] = useState(false);
  const [outcome, setOutcome] = useState('');
  const info = useQuery({
    queryKey: ['app-info'],
    queryFn: () => client.getAppInfo(),
    staleTime: Infinity,
  });
  const preferences = useQuery({
    queryKey: ['update-preferences'],
    queryFn: () => client.getUpdatePreferences(),
  });

  async function checkNow() {
    setChecking(true);
    setOutcome('');
    try {
      const check = await client.checkForUpdate();
      if (isAnnounced(check)) {
        onUpdateAnnounced(check);
        return;
      }
      setOutcome(CHECK_OUTCOME[check.status as keyof typeof CHECK_OUTCOME]);
    } catch (e) {
      setOutcome(e instanceof Error ? e.message : CHECK_OUTCOME.unavailable);
    } finally {
      setChecking(false);
    }
  }

  async function toggleStartupCheck(checkOnStartup: boolean) {
    try {
      const saved = await client.saveUpdatePreferences({ checkOnStartup });
      queryClient.setQueryData(['update-preferences'], saved);
    } catch (e) {
      setOutcome(e instanceof Error ? e.message : 'Não foi possível gravar a preferência.');
    }
  }

  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>Sobre o AIMOB</h2>
        {info.data ? (
          <dl className="runtime-about">
            <dt>Versão do aplicativo</dt>
            <dd>{info.data.appVersion}</dd>
            <dt>Motor de cálculo</dt>
            <dd>{info.data.engineVersion}</dd>
            <dt>Esquema do banco local</dt>
            <dd>{info.data.schemaVersion}</dd>
          </dl>
        ) : info.isError ? (
          <p role="alert">Não foi possível ler as versões do aplicativo.</p>
        ) : (
          <p>Lendo as versões…</p>
        )}
        <p>Informe estas versões ao relatar um problema.</p>
        <h3>Atualizações</h3>
        <label className="runtime-check">
          <input
            type="checkbox"
            checked={preferences.data?.checkOnStartup ?? true}
            disabled={!preferences.data}
            onChange={event => void toggleStartupCheck(event.target.checked)}
          />
          Procurar atualizações ao abrir o AIMOB
        </label>
        {outcome && <p role="status">{outcome}</p>}
        <div className="runtime-actions">
          <button type="button" disabled={checking} onClick={() => void checkNow()}>
            {checking ? 'Procurando…' : 'Procurar atualizações'}
          </button>
          <button type="button" autoFocus onClick={onClose}>
            Fechar
          </button>
        </div>
      </section>
    </div>
  );
}
