import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from '#test';
import { AimobClientError, createMemoryClient, type PeriodicBackupStatus } from '../client';
import { formatBackupDate } from './confirmations';
import { RuntimeApp } from './RuntimeApp';

const TAKEN_AT = '2026-12-01T12:00:00+00:00';

async function statusWith(changes: Partial<PeriodicBackupStatus>): Promise<PeriodicBackupStatus> {
  return { ...(await createMemoryClient().getPeriodicBackup()), ...changes };
}

async function openPreferences() {
  fireEvent.click(await screen.findByRole('button', { name: 'Backup periódico' }));
  return screen.findByRole('dialog', { name: 'Backup periódico' });
}

describe('backup periódico', () => {
  it('mostra a data do último backup sem aviso quando está em dia', async () => {
    const status = await statusWith({ lastBackupAt: TAKEN_AT });
    const getPeriodicBackup = vi.fn().mockResolvedValue(status);
    render(<RuntimeApp client={createMemoryClient({ overrides: { getPeriodicBackup } })} />);

    await screen.findByText(`Último backup periódico: ${formatBackupDate(TAKEN_AT)}.`);
    expect(screen.queryByRole('alert')).toBeNull();
    expect(getPeriodicBackup).toHaveBeenCalledTimes(1);
  });

  it('espera o backup da abertura terminar e mostra o aviso da falha sem travar a bancada', async () => {
    const warning = 'O backup periódico não foi gravado em D:/backups: disco cheio.';
    const getPeriodicBackup = vi
      .fn()
      .mockResolvedValueOnce(await statusWith({ settled: false }))
      .mockResolvedValue(await statusWith({ warning }));
    render(<RuntimeApp client={createMemoryClient({ overrides: { getPeriodicBackup } })} />);

    await screen.findByText('Nenhum backup periódico encontrado na pasta de destino.');
    const create = screen.getByRole('button', { name: 'Nova avaliação' }) as HTMLButtonElement;
    expect(create.disabled).toBe(false);

    const alert = await screen.findByRole('alert', {}, { timeout: 5_000 });
    expect(alert.textContent).toBe(warning);
    expect(create.disabled).toBe(false);
  });

  it('grava a preferência com a pasta escolhida e permite voltar à padrão', async () => {
    const pickPeriodicBackupFolder = vi.fn().mockResolvedValue('D:/Copias');
    const client = createMemoryClient({ overrides: { pickPeriodicBackupFolder } });
    render(<RuntimeApp client={client} />);
    const { preferences, defaultFolder } = await client.getPeriodicBackup();

    const dialog = await openPreferences();
    expect(within(dialog).getByText(defaultFolder)).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Escolher pasta…' }));
    await within(dialog).findByText('D:/Copias');
    fireEvent.change(within(dialog).getByLabelText('Intervalo'), { target: { value: 'weekly' } });
    fireEvent.change(within(dialog).getByLabelText('Backups a manter'), { target: { value: '3' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Salvar preferência' }));

    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect((await client.getPeriodicBackup()).preferences).toEqual({
      enabled: true,
      interval: 'weekly',
      folder: 'D:/Copias',
      keep: 3,
    });

    const again = await openPreferences();
    fireEvent.click(within(again).getByRole('button', { name: 'Usar a pasta padrão' }));
    fireEvent.click(within(again).getByRole('checkbox'));
    fireEvent.click(within(again).getByRole('button', { name: 'Salvar preferência' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const saved = (await client.getPeriodicBackup()).preferences;
    expect(saved.folder).toBe(preferences.folder);
    expect(saved.enabled).toBe(false);
  });

  it('cancelar a escolha da pasta mantém a atual', async () => {
    const pickPeriodicBackupFolder = vi.fn().mockResolvedValue(null);
    const client = createMemoryClient({ overrides: { pickPeriodicBackupFolder } });
    render(<RuntimeApp client={client} />);
    const dialog = await openPreferences();
    const choose = within(dialog).getByRole('button', {
      name: 'Escolher pasta…',
    }) as HTMLButtonElement;
    fireEvent.click(choose);
    await waitFor(() => expect(pickPeriodicBackupFolder).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(choose.disabled).toBe(false));
    expect(
      within(dialog).getByText((await client.getPeriodicBackup()).defaultFolder),
    ).toBeTruthy();
  });

  it('mostra a recusa do núcleo e mantém o diálogo aberto', async () => {
    const savePeriodicBackupPreferences = vi
      .fn()
      .mockRejectedValue(
        new AimobClientError('A quantidade deve ficar entre 1 e 100.', 'invalid'),
      );
    const client = createMemoryClient({ overrides: { savePeriodicBackupPreferences } });
    render(<RuntimeApp client={client} />);

    const dialog = await openPreferences();
    fireEvent.change(within(dialog).getByLabelText('Backups a manter'), {
      target: { value: '500' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Salvar preferência' }));
    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('entre 1 e 100');
  });
});
