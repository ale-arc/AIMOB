import { useId, useState } from 'react';
import type { AimobClient } from './api';
import type { AnnouncedUpdate } from './updates';

type Phase =
  | { kind: 'idle' }
  | { kind: 'installing' }
  | { kind: 'started'; backupPath: string }
  | { kind: 'failed'; message: string };

/**
 * Mostra a versão anunciada e suas notas; só instala quando o usuário confirma. `guard` passa pela
 * coordenação de alterações pendentes antes, porque o instalador fecha o aplicativo.
 */
export function UpdateDialog({
  client,
  update,
  guard,
  onClose,
}: {
  client: AimobClient;
  update: AnnouncedUpdate;
  guard: (proceed: () => void) => void;
  onClose: () => void;
}) {
  const titleId = useId();
  const [phase, setPhase] = useState<Phase>({ kind: 'idle' });
  const { version, notes, publishedAt } = update.available;

  async function install() {
    setPhase({ kind: 'installing' });
    try {
      const result = await client.installUpdate(version);
      setPhase({ kind: 'started', backupPath: result.backupPath });
    } catch (e) {
      setPhase({
        kind: 'failed',
        message: e instanceof Error ? e.message : 'Não foi possível instalar a atualização.',
      });
    }
  }

  const installing = phase.kind === 'installing';
  return (
    <div className="runtime-modal-backdrop">
      <section
        className="runtime-card runtime-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId}>Atualização disponível</h2>
        <dl className="runtime-about">
          <dt>Versão instalada</dt>
          <dd>{update.currentVersion}</dd>
          <dt>Nova versão</dt>
          <dd>{version}</dd>
          {publishedAt && (
            <>
              <dt>Publicada em</dt>
              <dd>{publishedAt.slice(0, 10)}</dd>
            </>
          )}
        </dl>
        {notes && (
          <>
            <h3>Novidades</h3>
            <p className="runtime-update-notes">{notes}</p>
          </>
        )}
        {phase.kind === 'started' ? (
          <p role="status">
            Backup gravado em {phase.backupPath}. O instalador foi iniciado e fechará o AIMOB para
            concluir a atualização.
          </p>
        ) : (
          <p>
            Antes de instalar, o AIMOB grava um backup completo dos dados locais na pasta de
            backups e confere a assinatura do pacote. O aplicativo será fechado durante a
            instalação.
          </p>
        )}
        {installing && <p role="status">Baixando e conferindo a atualização…</p>}
        {phase.kind === 'failed' && <p role="alert">{phase.message}</p>}
        <div className="runtime-actions">
          <button type="button" autoFocus disabled={installing} onClick={onClose}>
            {phase.kind === 'started' ? 'Fechar' : 'Agora não'}
          </button>
          {phase.kind !== 'started' && (
            <button type="button" disabled={installing} onClick={() => guard(() => void install())}>
              Instalar a versão {version}
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
