import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from '#test';
import { AimobClientError, createMemoryClient } from '../client';
import { newDocument } from './document';
import { RuntimeApp } from './RuntimeApp';

describe('RuntimeApp offline', () => {
  it('abre diretamente na bancada local sem login/organização e lista avaliações salvas', async () => {
    const existing = {
      id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
      revision: 1,
      documentHash: 'hash-inicial',
      updatedAt: '2026-11-21T10:00:00Z',
      document: { ...newDocument(true), title: 'Apartamento Asa Sul' },
    };
    const client = createMemoryClient({ appraisals: [existing] });

    render(<RuntimeApp client={client} />);

    expect(screen.queryByLabelText('E-mail')).toBeNull();
    expect(screen.queryByLabelText('Organização')).toBeNull();
    expect(await screen.findByText('Apartamento Asa Sul')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Apartamento Asa Sul/ }));
    expect(await screen.findByRole('heading', { name: 'Apartamento Asa Sul' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Excluir avaliação' }));
    const dialog = await screen.findByRole('dialog', { name: 'Excluir avaliação?' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir definitivamente' }));
    await waitFor(() => expect(screen.queryByText('Apartamento Asa Sul')).toBeNull());
    expect(await screen.findByText('Nenhuma avaliação cadastrada.')).toBeInTheDocument();
  });

  it('marca a avaliação divergente do selo como incidente e deixa abrir as outras', async () => {
    const intact = {
      id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
      revision: 2,
      documentHash: 'hash-integro',
      updatedAt: '2026-11-21T10:00:00Z',
      document: { ...newDocument(true), title: 'Apartamento Asa Sul' },
    };
    const divergent = {
      id: '5b0c3f7e-2d1a-4c8b-9e6f-0a1b2c3d4e5f',
      revision: 1,
      documentHash: 'hash-divergente',
      updatedAt: '2026-11-22T10:00:00Z',
      document: { ...newDocument(true), title: 'Casa Adulterada' },
    };
    const client = createMemoryClient({
      appraisals: [intact, divergent],
      integrityIncidents: [divergent.id],
    });

    render(<RuntimeApp client={client} />);

    const incident = await screen.findByRole('note', {
      name: `Incidente de integridade da avaliação ${divergent.id}`,
    });
    expect(incident).toHaveTextContent('Integridade da avaliação divergente do selo.');
    // Nada do conteúdo lido aparece, e o incidente não abre.
    expect(screen.queryByText('Casa Adulterada')).toBeNull();
    expect(within(incident).queryByRole('button')).toBeNull();
    await expect(client.getAppraisal(divergent.id)).rejects.toMatchObject({ code: 'integrity' });

    fireEvent.click(screen.getByRole('button', { name: /Apartamento Asa Sul/ }));
    expect(await screen.findByRole('heading', { name: 'Apartamento Asa Sul' })).toBeInTheDocument();
  });

  it('exige confirmação explícita listando o que a exclusão apaga e cancela sem apagar', async () => {
    const existing = {
      id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
      revision: 3,
      documentHash: 'hash-inicial',
      updatedAt: '2026-11-21T10:00:00Z',
      document: { ...newDocument(true), title: 'Casa Lago Norte' },
    };
    const appraisalDeletionImpact = vi.fn().mockResolvedValue({
      revisions: 3,
      executions: 2,
      framingReviews: 1,
      decisions: 1,
      reports: 2,
      reportPdfs: 3,
    });
    const deleteAppraisal = vi.fn().mockResolvedValue(undefined);
    const client = createMemoryClient({
      appraisals: [existing],
      overrides: { appraisalDeletionImpact, deleteAppraisal },
    });

    render(<RuntimeApp client={client} />);
    fireEvent.click(await screen.findByRole('button', { name: /Casa Lago Norte/ }));
    fireEvent.click(screen.getByRole('button', { name: 'Excluir avaliação' }));

    const dialog = await screen.findByRole('dialog', { name: 'Excluir avaliação?' });
    expect(appraisalDeletionImpact).toHaveBeenCalledWith(existing.id);
    expect(dialog).toHaveTextContent('Casa Lago Norte');
    expect(dialog).toHaveTextContent('3 revisões');
    expect(dialog).toHaveTextContent('2 execuções');
    expect(dialog).toHaveTextContent('1 enquadramento');
    expect(dialog).toHaveTextContent('1 decisão');
    expect(dialog).toHaveTextContent('2 laudos');
    expect(dialog).toHaveTextContent('3 PDFs derivados');
    expect(dialog).toHaveTextContent('também são apagados do computador');
    expect(dialog).toHaveTextContent('não pode ser desfeita');
    expect(deleteAppraisal).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancelar' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(deleteAppraisal).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: /Casa Lago Norte/ })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Excluir avaliação' }));
    const again = await screen.findByRole('dialog', { name: 'Excluir avaliação?' });
    fireEvent.click(within(again).getByRole('button', { name: 'Excluir definitivamente' }));
    await waitFor(() => expect(deleteAppraisal).toHaveBeenCalledWith(existing.id));
  });

  it('mostra data e contagens do pacote antes de restaurar e cancela sem aplicar', async () => {
    const manifest = {
      formatVersion: 1,
      appVersion: '0.1.0',
      createdAt: '2026-11-21T12:00:00Z',
      files: [],
      counts: {
        appraisals: 4,
        revisions: 9,
        executions: 3,
        framingReviews: 2,
        decisions: 2,
        reports: 1,
        blobs: 7,
      },
    };
    const inspectBackup = vi
      .fn()
      .mockResolvedValueOnce({ selected: false, sourcePath: null, manifest: null })
      .mockResolvedValue({ selected: true, sourcePath: 'C:/Backups/pacote.zip', manifest });
    const restoreBackup = vi.fn().mockResolvedValue({
      restored: true,
      sourcePath: 'C:/Backups/pacote.zip',
      safetyBackupPath: 'C:/AppData/backups/aimob-pre-restore.zip',
      manifest,
    });
    const client = createMemoryClient({ overrides: { inspectBackup, restoreBackup } });

    render(<RuntimeApp client={client} />);
    expect(await screen.findByText('Nenhuma avaliação cadastrada.')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));
    await waitFor(() => expect(inspectBackup).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole('dialog')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));
    const dialog = await screen.findByRole('dialog', { name: 'Restaurar backup?' });
    expect(dialog).toHaveTextContent('C:/Backups/pacote.zip');
    expect(dialog).toHaveTextContent('21/11/2026');
    expect(dialog).toHaveTextContent('4 avaliações');
    expect(dialog).toHaveTextContent('9 revisões');
    expect(dialog).toHaveTextContent('7 arquivos');
    expect(dialog).toHaveTextContent('substitui');
    expect(restoreBackup).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancelar' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(restoreBackup).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));
    const again = await screen.findByRole('dialog', { name: 'Restaurar backup?' });
    fireEvent.click(within(again).getByRole('button', { name: 'Restaurar e substituir' }));
    await waitFor(() => expect(restoreBackup).toHaveBeenCalledWith('C:/Backups/pacote.zip'));
    expect(await screen.findByRole('status')).toHaveTextContent('Backup restaurado');
  });

  it('abre o exemplo de referência com os 34 dados e o modelo transformado', async () => {
    const client = createMemoryClient();

    render(<RuntimeApp client={client} />);

    fireEvent.click(screen.getByRole('button', { name: 'Abrir exemplo' }));
    expect(
      await screen.findByRole('heading', { name: 'Exemplo — terreno urbano' }),
    ).toBeInTheDocument();
    const [listed] = await client.listAppraisals();
    const saved = listed?.kind === 'verified' ? listed.appraisal : undefined;
    expect(saved?.document.sample).toHaveLength(34);
    expect(saved?.document.dependentTransformation).toBe('sqrt');
    expect(saved?.document.transformations).toEqual({
      area_terreno: 'log',
      vocacao: 'inverse',
      benfeitorias: 'identity',
      localizacao: 'square',
    });
    expect(saved?.document.subjects[0]?.values).toEqual({
      area_terreno: 471.79,
      vocacao: 2,
      benfeitorias: 2,
      localizacao: 2,
    });
  });

  it('permite criar demonstração e editar o Perfil do Avaliador preenchendo a aba Laudo', async () => {
    const client = createMemoryClient();

    render(<RuntimeApp client={client} />);

    fireEvent.click(screen.getByRole('button', { name: 'Perfil do Avaliador' }));
    const dialog = await screen.findByRole('dialog', { name: 'Perfil do Avaliador' });
    expect(dialog).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText('Nome do profissional'), {
      target: { value: 'Maria Oliveira' },
    });
    fireEvent.change(screen.getByLabelText('Registro CREA/CAU'), {
      target: { value: 'CREA-SP 506070/D' },
    });
    fireEvent.change(screen.getByLabelText('Escritório'), {
      target: { value: 'Oliveira Avaliações' },
    });
    fireEvent.change(screen.getByLabelText('Cidade'), {
      target: { value: 'Campinas' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Salvar perfil' }));

    expect(await screen.findByText('Maria Oliveira · CREA-SP 506070/D')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Abrir demonstração' }));
    expect(await screen.findByRole('heading', { name: 'Avaliação demonstrativa' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
    await waitFor(() => {
      expect(screen.getByLabelText('Responsável técnico')).toHaveValue('Maria Oliveira');
    });
    expect(screen.getByLabelText('Registro profissional')).toHaveValue('CREA-SP 506070/D');
  });

  it('exporta e restaura backup local recarregando perfil e lista de avaliações', async () => {
    const restoredAppraisal = {
      id: 'd4a26a99-9439-4a12-a8ab-1d150c6df001',
      revision: 3,
      documentHash: 'hash-restaurado',
      updatedAt: '2026-11-21T12:00:00Z',
      document: { ...newDocument(true), title: 'Caso Restaurado do Backup' },
    };
    const listAppraisals = vi
      .fn()
      .mockResolvedValueOnce([])
      .mockResolvedValue([{ kind: 'verified', appraisal: restoredAppraisal }]);
    const getLocalProfile = vi
      .fn()
      .mockResolvedValueOnce({
        evaluatorName: '',
        professionalRegistration: '',
        officeName: '',
        city: '',
        updatedAt: '2026-11-21T10:00:00Z',
      })
      .mockResolvedValue({
        evaluatorName: 'Avaliador Restaurado',
        professionalRegistration: 'CREA-RJ 77889/D',
        officeName: 'Escritório RJ',
        city: 'Rio de Janeiro',
        updatedAt: '2026-11-21T12:00:00Z',
      });
    const exportDiagnostic = vi.fn().mockResolvedValue({
      exported: true,
      path: 'C:/Diagnosticos/aimob-diagnostico.zip',
      sizeBytes: 1024,
      manifest: null,
    });
    const exportBackup = vi.fn().mockResolvedValue({
      exported: true,
      path: 'C:/Backups/aimob-teste.zip',
      sha256: 'a'.repeat(64),
      sizeBytes: 4096,
      manifest: {
        formatVersion: 1,
        appVersion: '0.1.0',
        createdAt: '2026-11-21T12:00:00Z',
        files: [],
        counts: {
          appraisals: 0,
          revisions: 0,
          executions: 0,
          framingReviews: 0,
          decisions: 0,
          reports: 0,
          blobs: 0,
        },
      },
    });
    const inspectBackup = vi
      .fn()
      .mockRejectedValueOnce(
        new AimobClientError('Arquivo de backup corrompido ou divergente.', 'integrity'),
      )
      .mockResolvedValueOnce({
        selected: true,
        sourcePath: 'C:/Backups/aimob-teste.zip',
        manifest: {
          formatVersion: 1,
          appVersion: '0.1.0',
          createdAt: '2026-11-21T12:00:00Z',
          files: [],
          counts: {
            appraisals: 1,
            revisions: 3,
            executions: 1,
            framingReviews: 1,
            decisions: 1,
            reports: 1,
            blobs: 2,
          },
        },
      });
    const restoreBackup = vi
      .fn()
      .mockResolvedValueOnce({
        restored: true,
        sourcePath: 'C:/Backups/aimob-teste.zip',
        safetyBackupPath: 'C:/AppData/backups/aimob-pre-restore.zip',
        manifest: {
          formatVersion: 1,
          appVersion: '0.1.0',
          createdAt: '2026-11-21T12:00:00Z',
          files: [],
          counts: {
            appraisals: 1,
            revisions: 3,
            executions: 1,
            framingReviews: 1,
            decisions: 1,
            reports: 1,
            blobs: 2,
          },
        },
      });

    const client = createMemoryClient({
      overrides: {
        listAppraisals,
        getLocalProfile,
        exportBackup,
        inspectBackup,
        restoreBackup,
        exportDiagnostic,
      },
    });

    render(<RuntimeApp client={client} />);

    expect(await screen.findByText('Nenhuma avaliação cadastrada.')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Exportar backup' }));
    expect(await screen.findByRole('status')).toHaveTextContent(
      'Backup exportado em C:/Backups/aimob-teste.zip',
    );

    fireEvent.click(screen.getByRole('button', { name: 'Exportar diagnóstico' }));
    expect(await screen.findByRole('status')).toHaveTextContent(
      'Diagnóstico exportado em C:/Diagnosticos/aimob-diagnostico.zip',
    );
    expect(exportDiagnostic).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Arquivo de backup corrompido ou divergente.',
    );
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(restoreBackup).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));
    const confirm = await screen.findByRole('dialog', { name: 'Restaurar backup?' });
    fireEvent.click(within(confirm).getByRole('button', { name: 'Restaurar e substituir' }));
    expect(await screen.findByText('Caso Restaurado do Backup')).toBeInTheDocument();
    expect(await screen.findByText('Avaliador Restaurado · CREA-RJ 77889/D')).toBeInTheDocument();
    expect(await screen.findByRole('status')).toHaveTextContent(
      'Backup restaurado (1 avaliações, 2 arquivos). Cópia de segurança salva em C:/AppData/backups/aimob-pre-restore.zip.',
    );
  });

  it('mostra na área Sobre as versões do app, do motor e do esquema do banco', async () => {
    const getAppInfo = vi.fn().mockResolvedValue({
      appVersion: '1.4.2',
      engineVersion: 'aimob-engine:1.4.2',
      schemaVersion: 7,
    });
    render(<RuntimeApp client={createMemoryClient({ overrides: { getAppInfo } })} />);

    fireEvent.click(screen.getByRole('button', { name: 'Sobre' }));
    const dialog = await screen.findByRole('dialog', { name: 'Sobre o AIMOB' });
    expect(await within(dialog).findByText('1.4.2')).toBeInTheDocument();
    expect(within(dialog).getByText('aimob-engine:1.4.2')).toBeInTheDocument();
    expect(within(dialog).getByText('7')).toBeInTheDocument();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Fechar' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(getAppInfo).toHaveBeenCalledTimes(1);
  });
});
