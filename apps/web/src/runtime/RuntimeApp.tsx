import { useState, type FormEvent } from 'react';
import {
  QueryClient,
  QueryClientProvider,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import { Brand } from '../components/Brand';
import { AboutDialog } from './AboutDialog';
import {
  createTauriClient,
  type AimobClient,
  type AppraisalDeletionImpact,
  type BackupManifest,
  type LocalProfileInput,
} from './api';
import { ConfirmDialog } from './ConfirmDialog';
import {
  describeBackupContents,
  describeDeletionImpact,
  describeLastBackup,
  formatBackupDate,
} from './confirmations';
import { newDocument } from './document';
import { terrenoReferenciaDocument } from './examples';
import { PeriodicBackupDialog } from './PeriodicBackupDialog';
import { Workbench } from './Workbench';
import { webRecoveryStore, type RecoveryStore } from './recovery';
import { TransitionDialog, type PendingChanges } from './TransitionDialog';
import { UpdateDialog } from './UpdateDialog';
import { useStartupUpdateCheck, type AnnouncedUpdate } from './updates';
import './runtime.css';

const defaultClient = createTauriClient();
const defaultRecoveryStore = webRecoveryStore();
/** Intervalo da releitura enquanto o backup da abertura não termina. */
const OPENING_BACKUP_POLL_MS = 1_000;

export function RuntimeApp({
  client = defaultClient,
  recoveryStore = defaultRecoveryStore,
}: {
  client?: AimobClient;
  recoveryStore?: RecoveryStore;
}) {
  const [queryClient] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: {
            retry: false,
            refetchOnWindowFocus: false,
          },
        },
      }),
  );

  return (
    <QueryClientProvider client={queryClient}>
      <Workspace client={client} recoveryStore={recoveryStore} />
    </QueryClientProvider>
  );
}

function emptyProfileDraft(): LocalProfileInput {
  return {
    evaluatorName: '',
    professionalRegistration: '',
    officeName: '',
    city: '',
  };
}

function Workspace({ client, recoveryStore }: { client: AimobClient; recoveryStore: RecoveryStore }) {
  // Coordenador de transição: sair da avaliação com trabalho local exige uma decisão explícita.
  const [pendingChanges, setPendingChanges] = useState<PendingChanges | null>(null);
  const [transition, setTransition] = useState<{
    destination: string;
    changes: PendingChanges;
    proceed: () => void;
  } | null>(null);
  function guarded(destination: string, proceed: () => void) {
    if (pendingChanges) setTransition({ destination, changes: pendingChanges, proceed });
    else proceed();
  }
  const queryClient = useQueryClient();
  const [current, setCurrent] = useState<RuntimeAppraisal | null>(null);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [periodicBackupOpen, setPeriodicBackupOpen] = useState(false);
  const [announcedUpdate, setAnnouncedUpdate] = useState<AnnouncedUpdate | null>(null);
  useStartupUpdateCheck(client, setAnnouncedUpdate);
  const [profileDraft, setProfileDraft] = useState<LocalProfileInput>(emptyProfileDraft);
  const [pendingDeletion, setPendingDeletion] = useState<{
    appraisal: RuntimeAppraisal;
    impact: AppraisalDeletionImpact;
  } | null>(null);
  const [pendingRestore, setPendingRestore] = useState<{
    sourcePath: string;
    manifest: BackupManifest;
  } | null>(null);

  const profile = useQuery({
    queryKey: ['local-profile'],
    queryFn: () => client.getLocalProfile(),
  });
  const cases = useQuery({
    queryKey: ['appraisals'],
    queryFn: () => client.listAppraisals(),
  });
  const periodicBackup = useQuery({
    queryKey: ['periodic-backup'],
    queryFn: () => client.getPeriodicBackup(),
    refetchInterval: ({ state }) =>
      state.data?.settled === false ? OPENING_BACKUP_POLL_MS : false,
  });

  function openProfileModal() {
    setProfileDraft({
      evaluatorName: profile.data?.evaluatorName ?? '',
      professionalRegistration: profile.data?.professionalRegistration ?? '',
      officeName: profile.data?.officeName ?? '',
      city: profile.data?.city ?? '',
    });
    setProfileOpen(true);
    setError('');
  }

  async function saveProfile(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    try {
      await client.saveLocalProfile(profileDraft);
      await profile.refetch();
      setProfileOpen(false);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao salvar o perfil do avaliador.');
    } finally {
      setBusy(false);
    }
  }

  async function createAppraisal(document: RuntimeDocument) {
    setBusy(true);
    setError('');
    try {
      const next = await client.createAppraisal(document);
      setCurrent(next);
      await cases.refetch();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao criar avaliação.');
    } finally {
      setBusy(false);
    }
  }

  async function requestDeleteSelectedAppraisal() {
    if (!current) {
      return;
    }
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const impact = await client.appraisalDeletionImpact(current.id);
      setPendingDeletion({ appraisal: current, impact });
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao preparar a exclusão da avaliação.');
    } finally {
      setBusy(false);
    }
  }

  async function confirmDeleteAppraisal() {
    if (!pendingDeletion) {
      return;
    }
    setBusy(true);
    setError('');
    try {
      await client.deleteAppraisal(pendingDeletion.appraisal.id);
      // A avaliação deixou de existir: sua recuperação local não tem mais a quem servir.
      recoveryStore.removeAppraisal(pendingDeletion.appraisal.id);
      setPendingDeletion(null);
      setCurrent(null);
      await cases.refetch();
    } catch (e) {
      setPendingDeletion(null);
      setError(e instanceof Error ? e.message : 'Falha ao excluir avaliação.');
    } finally {
      setBusy(false);
    }
  }

  async function handleExportBackup() {
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const result = await client.exportBackup();
      if (result.exported) {
        const appraisals = result.manifest?.counts.appraisals ?? 0;
        const blobs = result.manifest?.counts.blobs ?? 0;
        setNotice(
          `Backup exportado em ${result.path ?? 'arquivo local'} (${appraisals} avaliações, ${blobs} arquivos).`,
        );
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao exportar backup local.');
    } finally {
      setBusy(false);
    }
  }

  async function handleExportDiagnostic() {
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const result = await client.exportDiagnostic();
      if (result.exported) {
        setNotice(
          `Diagnóstico exportado em ${result.path ?? 'arquivo local'}. Ele contém só os registros técnicos do aplicativo, sem dados das avaliações.`,
        );
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao exportar o diagnóstico.');
    } finally {
      setBusy(false);
    }
  }

  async function requestRestoreBackup() {
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const inspected = await client.inspectBackup();
      if (inspected.selected && inspected.sourcePath && inspected.manifest) {
        setPendingRestore({ sourcePath: inspected.sourcePath, manifest: inspected.manifest });
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao ler o pacote de backup.');
    } finally {
      setBusy(false);
    }
  }

  async function confirmRestoreBackup() {
    if (!pendingRestore) {
      return;
    }
    const { sourcePath } = pendingRestore;
    setPendingRestore(null);
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const result = await client.restoreBackup(sourcePath);
      if (result.restored) {
        setCurrent(null);
        await queryClient.invalidateQueries();
        await Promise.all([profile.refetch(), cases.refetch()]);
        const appraisals = result.manifest?.counts.appraisals ?? 0;
        const blobs = result.manifest?.counts.blobs ?? 0;
        const safetySuffix = result.safetyBackupPath
          ? ` Cópia de segurança salva em ${result.safetyBackupPath}.`
          : '';
        setNotice(
          `Backup restaurado (${appraisals} avaliações, ${blobs} arquivos).${safetySuffix}`,
        );
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Falha ao restaurar backup local.');
    } finally {
      setBusy(false);
    }
  }

  const profileLabel = profile.data?.evaluatorName
    ? [profile.data.evaluatorName, profile.data.professionalRegistration]
        .filter(Boolean)
        .join(' · ')
    : 'Perfil do avaliador não configurado';

  return (
    <div className="runtime-shell">
      <header className="runtime-header">
        <Brand />
        <span className="runtime-tag">Avaliações urbanas · Bancada local</span>
        <div className="runtime-session">
          <span>{profileLabel}</span>
          <button type="button" disabled={busy} onClick={openProfileModal}>
            Perfil do Avaliador
          </button>
          <button type="button" disabled={busy} onClick={() => void handleExportBackup()}>
            Exportar backup
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => guarded('restaurar um backup', () => void requestRestoreBackup())}
          >
            Restaurar backup
          </button>
          <button
            type="button"
            disabled={!periodicBackup.data}
            onClick={() => setPeriodicBackupOpen(true)}
          >
            Backup periódico
          </button>
          <button type="button" disabled={busy} onClick={() => void handleExportDiagnostic()}>
            Exportar diagnóstico
          </button>
          <button type="button" onClick={() => setAboutOpen(true)}>
            Sobre
          </button>
        </div>
      </header>

      <div className="runtime-layout">
        <aside className="runtime-sidebar">
          <p className="runtime-kicker">BANCADA LOCAL</p>
          <div className="runtime-sidebar-actions">
            <button
              className="primary"
              disabled={busy}
              onClick={() =>
                guarded('criar uma nova avaliação', () => void createAppraisal(newDocument()))
              }
            >
              Nova avaliação
            </button>
            <button
              disabled={busy}
              onClick={() =>
                guarded('abrir a demonstração', () => void createAppraisal(newDocument(true)))
              }
            >
              Abrir demonstração
            </button>
            <button
              disabled={busy}
              title="Modelo de referência de terreno urbano: 34 dados e regressão com √(Valor total)"
              onClick={() =>
                guarded('abrir o exemplo', () => void createAppraisal(terrenoReferenciaDocument()))
              }
            >
              Abrir exemplo
            </button>
            <button
              disabled={busy || !current}
              onClick={() => void requestDeleteSelectedAppraisal()}
            >
              Excluir avaliação
            </button>
          </div>
          <p className="runtime-backup-status">
            {periodicBackup.data
              ? describeLastBackup(periodicBackup.data)
              : periodicBackup.error && 'Não foi possível ler a situação do backup periódico.'}
          </p>
          <h2>Avaliações</h2>
          {cases.data?.map(item =>
            item.kind === 'integrityIncident' ? (
              // Só identidade e motivo chegam do núcleo: o incidente é mostrado, não aberto.
              <div
                className="runtime-case runtime-case-incident"
                key={item.appraisalId}
                role="note"
                aria-label={`Incidente de integridade da avaliação ${item.appraisalId}`}
              >
                <strong>Incidente de integridade</strong>
                <small>{item.reason}</small>
                <small>Avaliação {item.appraisalId}</small>
              </div>
            ) : (
              <button
                className={`runtime-case ${current?.id === item.appraisal.id ? 'selected' : ''}`}
                key={item.appraisal.id}
                onClick={() => {
                  if (current?.id === item.appraisal.id) return;
                  guarded('abrir outra avaliação', () => {
                    setCurrent(item.appraisal);
                    setError('');
                  });
                }}
              >
                <strong>{item.appraisal.document.title}</strong>
                <small>
                  Revisão {item.appraisal.revision} ·{' '}
                  {new Date(item.appraisal.updatedAt).toLocaleDateString('pt-BR')}
                </small>
              </button>
            ),
          )}
          {cases.data?.length === 0 && <p>Nenhuma avaliação cadastrada.</p>}
        </aside>

        <main className="runtime-main">
          {(error || profile.error || cases.error) && (
            <p role="alert" className="runtime-error">
              {error || profile.error?.message || cases.error?.message}
            </p>
          )}
          {periodicBackup.data?.warning && (
            <p role="alert" className="runtime-error">
              {periodicBackup.data.warning}
            </p>
          )}
          {notice && (
            <p role="status" className="runtime-notice">
              {notice}
            </p>
          )}

          {/* Antes do diálogo de transição, que precisa ficar por cima ao instalar. */}
          {announcedUpdate && (
            <UpdateDialog
              client={client}
              update={announcedUpdate}
              guard={proceed => guarded('instalar a atualização', proceed)}
              onClose={() => setAnnouncedUpdate(null)}
            />
          )}

          {transition && (
            <TransitionDialog
              destination={transition.destination}
              changes={transition.changes}
              onCancel={() => setTransition(null)}
              onProceed={() => {
                setTransition(null);
                transition.proceed();
              }}
            />
          )}

          {pendingDeletion && (
            <ConfirmDialog
              title="Excluir avaliação?"
              confirmLabel="Excluir definitivamente"
              busy={busy}
              onCancel={() => setPendingDeletion(null)}
              onConfirm={() => void confirmDeleteAppraisal()}
            >
              <p>
                A avaliação <strong>{pendingDeletion.appraisal.document.title}</strong> será apagada
                junto com {describeDeletionImpact(pendingDeletion.impact)}. Os arquivos de
                evidências, laudos e PDFs que nenhuma outra avaliação usa também são apagados do
                computador.
              </p>
              <p>
                Esta ação não pode ser desfeita. Exporte um backup antes se quiser guardar uma
                cópia.
              </p>
            </ConfirmDialog>
          )}

          {pendingRestore && (
            <ConfirmDialog
              title="Restaurar backup?"
              confirmLabel="Restaurar e substituir"
              busy={busy}
              onCancel={() => setPendingRestore(null)}
              onConfirm={() => void confirmRestoreBackup()}
            >
              <p>
                Pacote <code>{pendingRestore.sourcePath}</code>, criado em{' '}
                {formatBackupDate(pendingRestore.manifest.createdAt)}, contém{' '}
                {describeBackupContents(pendingRestore.manifest)}.
              </p>
              <p>
                A restauração substitui todas as avaliações, laudos e o perfil atuais por este
                conteúdo. Antes de aplicar, uma cópia de segurança dos dados atuais é salva na
                pasta de backups.
              </p>
            </ConfirmDialog>
          )}

          {aboutOpen && (
            <AboutDialog
              client={client}
              onClose={() => setAboutOpen(false)}
              onUpdateAnnounced={update => {
                setAboutOpen(false);
                setAnnouncedUpdate(update);
              }}
            />
          )}
          {periodicBackupOpen && periodicBackup.data && (
            <PeriodicBackupDialog
              client={client}
              status={periodicBackup.data}
              onClose={() => setPeriodicBackupOpen(false)}
              onSaved={status => {
                queryClient.setQueryData(['periodic-backup'], status);
                setPeriodicBackupOpen(false);
              }}
            />
          )}
          {profileOpen && (
            <div className="runtime-modal-backdrop">
              <section
                className="runtime-card runtime-modal"
                role="dialog"
                aria-modal="true"
                aria-labelledby="evaluator-profile-title"
              >
                <h2 id="evaluator-profile-title">Perfil do Avaliador</h2>
                <p>
                  Os dados abaixo pré-preenchem o enquadramento profissional, a adoção de valor e
                  os laudos gerados localmente.
                </p>
                <form onSubmit={saveProfile}>
                  <div className="runtime-form-grid">
                    <label>
                      Nome do profissional
                      <input
                        value={profileDraft.evaluatorName}
                        onChange={e =>
                          setProfileDraft(draft => ({
                            ...draft,
                            evaluatorName: e.target.value,
                          }))
                        }
                      />
                    </label>
                    <label>
                      Registro CREA/CAU
                      <input
                        value={profileDraft.professionalRegistration}
                        onChange={e =>
                          setProfileDraft(draft => ({
                            ...draft,
                            professionalRegistration: e.target.value,
                          }))
                        }
                      />
                    </label>
                    <label>
                      Escritório
                      <input
                        value={profileDraft.officeName}
                        onChange={e =>
                          setProfileDraft(draft => ({
                            ...draft,
                            officeName: e.target.value,
                          }))
                        }
                      />
                    </label>
                    <label>
                      Cidade
                      <input
                        value={profileDraft.city}
                        onChange={e =>
                          setProfileDraft(draft => ({
                            ...draft,
                            city: e.target.value,
                          }))
                        }
                      />
                    </label>
                  </div>
                  <div className="runtime-actions">
                    <button type="submit" className="primary" disabled={busy}>
                      {busy ? 'Salvando…' : 'Salvar perfil'}
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => setProfileOpen(false)}
                    >
                      Fechar
                    </button>
                  </div>
                </form>
              </section>
            </div>
          )}

          {current ? (
            <Workbench
              key={current.id}
              client={client}
              appraisal={current}
              profile={profile.data}
              recoveryStore={recoveryStore}
              onPendingChanges={setPendingChanges}
              onSaved={next => {
                setCurrent(next);
                void cases.refetch();
              }}
            />
          ) : (
            <div className="runtime-welcome">
              <p className="runtime-kicker">DADOS · MÉTODO · DECISÃO · LAUDO</p>
              <h1>Uma avaliação com memória.</h1>
              <p>
                Abra uma avaliação salva, inicie um novo caso ou carregue a demonstração. Todos os
                dados, cálculos e laudos permanecem salvos localmente no seu computador.
              </p>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
