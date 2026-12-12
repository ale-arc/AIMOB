import { useId, useState, type FormEvent } from 'react';
import type { AimobClient, PeriodicBackupInterval, PeriodicBackupStatus } from './api';
import { describeLastBackup } from './confirmations';

/** Preferência do backup periódico desta máquina. Só o núcleo valida e grava; a recusa aparece aqui. */
export function PeriodicBackupDialog({
  client,
  status,
  onClose,
  onSaved,
}: {
  client: AimobClient;
  status: PeriodicBackupStatus;
  onClose: () => void;
  onSaved: (status: PeriodicBackupStatus) => void;
}) {
  const titleId = useId();
  const [enabled, setEnabled] = useState(status.preferences.enabled);
  const [interval, setInterval] = useState<PeriodicBackupInterval>(status.preferences.interval);
  const [folder, setFolder] = useState(status.preferences.folder);
  const [keep, setKeep] = useState(String(status.preferences.keep));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function attempt(action: () => Promise<void>, failure: string) {
    setBusy(true);
    setError('');
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error ? e.message : failure);
    } finally {
      setBusy(false);
    }
  }

  function chooseFolder() {
    return attempt(async () => {
      const picked = await client.pickPeriodicBackupFolder();
      if (picked !== null) setFolder(picked);
    }, 'Não foi possível escolher a pasta.');
  }

  function save(event: FormEvent) {
    event.preventDefault();
    return attempt(async () => {
      const preferences = { enabled, interval, folder, keep: Number(keep) };
      onSaved(await client.savePeriodicBackupPreferences(preferences));
    }, 'Não foi possível gravar a preferência de backup periódico.');
  }

  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>Backup periódico</h2>
        <p>
          Ao abrir, o AIMOB grava um backup completo se o último for mais antigo que o intervalo. A
          preferência vale só para este computador.
        </p>
        <p>{describeLastBackup(status)}</p>
        <form onSubmit={event => void save(event)}>
          <label className="runtime-check">
            <input
              type="checkbox"
              checked={enabled}
              onChange={event => setEnabled(event.target.checked)}
            />
            Fazer backup periódico ao abrir o AIMOB
          </label>
          <div className="runtime-form-grid">
            <label>
              Intervalo
              <select
                value={interval}
                disabled={!enabled}
                onChange={event => setInterval(event.target.value as PeriodicBackupInterval)}
              >
                <option value="daily">Diário</option>
                <option value="weekly">Semanal</option>
              </select>
            </label>
            <label>
              Backups a manter
              <input
                type="number"
                min={1}
                step={1}
                required
                value={keep}
                disabled={!enabled}
                onChange={event => setKeep(event.target.value)}
              />
            </label>
          </div>
          <dl className="runtime-about">
            <dt>Pasta de destino</dt>
            <dd className="runtime-backup-folder">{folder ?? status.defaultFolder}</dd>
          </dl>
          <div className="runtime-actions">
            <button type="button" disabled={busy || !enabled} onClick={() => void chooseFolder()}>
              Escolher pasta…
            </button>
            {folder !== null && (
              <button type="button" disabled={busy || !enabled} onClick={() => setFolder(null)}>
                Usar a pasta padrão
              </button>
            )}
          </div>
          <p>
            Ao gravar um backup novo, os periódicos mais antigos desta pasta são apagados até
            restar a quantidade escolhida. Os backups exportados por você e os gravados antes de uma
            atualização ou restauração não são apagados.
          </p>
          {error && <p role="alert">{error}</p>}
          <div className="runtime-actions">
            <button type="submit" className="primary" disabled={busy}>
              {busy ? 'Aguarde…' : 'Salvar preferência'}
            </button>
            <button type="button" disabled={busy} onClick={onClose}>
              Fechar
            </button>
          </div>
        </form>
      </section>
    </div>
  );
}
