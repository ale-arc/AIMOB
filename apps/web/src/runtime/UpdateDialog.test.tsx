import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from '#test';
import { AimobClientError, createMemoryClient, type UpdateCheck } from '../client';
import { RuntimeApp } from './RuntimeApp';

const announced: UpdateCheck = {
  status: 'available',
  currentVersion: '0.1.0',
  available: {
    version: '0.2.0',
    notes: 'Correções do laudo.\nNovo relatório de diagnóstico.',
    publishedAt: '2026-12-01T12:00:00Z',
  },
};

describe('atualização do aplicativo', () => {
  it('na abertura mostra versão e notas e só instala com confirmação', async () => {
    const installUpdate = vi.fn().mockResolvedValue({
      version: '0.2.0',
      backupPath: 'C:/AppData/backups/aimob-pre-update-0.2.0.zip',
    });
    const client = createMemoryClient({
      overrides: { checkForUpdate: vi.fn().mockResolvedValue(announced), installUpdate },
    });
    render(<RuntimeApp client={client} />);

    const dialog = await screen.findByRole('dialog', { name: 'Atualização disponível' });
    expect(within(dialog).getByText('0.2.0')).toBeTruthy();
    expect(within(dialog).getByText(/Novo relatório de diagnóstico/)).toBeTruthy();
    expect(within(dialog).getByText(/backup completo/)).toBeTruthy();
    expect(installUpdate).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Instalar a versão 0.2.0' }));
    await within(dialog).findByText(/aimob-pre-update-0\.2\.0\.zip/);
    expect(installUpdate).toHaveBeenCalledWith('0.2.0');
  });

  it('"Agora não" fecha sem instalar', async () => {
    const installUpdate = vi.fn();
    const client = createMemoryClient({
      overrides: { checkForUpdate: vi.fn().mockResolvedValue(announced), installUpdate },
    });
    render(<RuntimeApp client={client} />);

    const dialog = await screen.findByRole('dialog', { name: 'Atualização disponível' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Agora não' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(installUpdate).not.toHaveBeenCalled();
  });

  it('não consulta na abertura quando a preferência está desligada', async () => {
    const checkForUpdate = vi.fn().mockResolvedValue(announced);
    const client = createMemoryClient({ overrides: { checkForUpdate } });
    await client.saveUpdatePreferences({ checkOnStartup: false });
    render(<RuntimeApp client={client} />);

    await screen.findByRole('button', { name: 'Sobre' });
    await new Promise(resolve => setTimeout(resolve, 0));
    expect(checkForUpdate).not.toHaveBeenCalled();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('sem rede a abertura segue em silêncio e o botão explica', async () => {
    const checkForUpdate = vi.fn().mockResolvedValue({
      status: 'unavailable',
      currentVersion: '0.1.0',
      available: null,
    } satisfies UpdateCheck);
    render(<RuntimeApp client={createMemoryClient({ overrides: { checkForUpdate } })} />);

    await waitFor(() => expect(checkForUpdate).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Sobre' }));
    const about = await screen.findByRole('dialog', { name: 'Sobre o AIMOB' });
    fireEvent.click(within(about).getByRole('button', { name: 'Procurar atualizações' }));
    await within(about).findByText(/Não foi possível consultar atualizações agora/);
  });

  it('o botão da área Sobre abre o diálogo quando há versão nova', async () => {
    const checkForUpdate = vi
      .fn()
      .mockResolvedValueOnce({ status: 'upToDate', currentVersion: '0.1.0', available: null })
      .mockResolvedValue(announced);
    render(<RuntimeApp client={createMemoryClient({ overrides: { checkForUpdate } })} />);
    await waitFor(() => expect(checkForUpdate).toHaveBeenCalledTimes(1));

    fireEvent.click(screen.getByRole('button', { name: 'Sobre' }));
    const about = await screen.findByRole('dialog', { name: 'Sobre o AIMOB' });
    fireEvent.click(within(about).getByRole('button', { name: 'Procurar atualizações' }));
    await screen.findByRole('dialog', { name: 'Atualização disponível' });
    expect(screen.queryByRole('dialog', { name: 'Sobre o AIMOB' })).toBeNull();
  });

  it('grava a preferência pela caixa da área Sobre', async () => {
    const client = createMemoryClient();
    render(<RuntimeApp client={client} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Sobre' }));
    const about = await screen.findByRole('dialog', { name: 'Sobre o AIMOB' });
    const box = await within(about).findByRole('checkbox', {
      name: 'Procurar atualizações ao abrir o AIMOB',
    });
    await waitFor(() => expect((box as HTMLInputElement).disabled).toBe(false));
    expect((box as HTMLInputElement).checked).toBe(true);

    fireEvent.click(box);
    await waitFor(async () =>
      expect(await client.getUpdatePreferences()).toEqual({ checkOnStartup: false }),
    );
    await waitFor(() => expect((box as HTMLInputElement).checked).toBe(false));
  });

  it('mostra a recusa do núcleo e mantém o diálogo aberto', async () => {
    const installUpdate = vi
      .fn()
      .mockRejectedValue(
        new AimobClientError(
          'O pacote de atualização não confere com a assinatura do AIMOB e foi descartado.',
          'integrity',
        ),
      );
    const client = createMemoryClient({
      overrides: { checkForUpdate: vi.fn().mockResolvedValue(announced), installUpdate },
    });
    render(<RuntimeApp client={client} />);

    const dialog = await screen.findByRole('dialog', { name: 'Atualização disponível' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Instalar a versão 0.2.0' }));
    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('não confere com a assinatura');
    expect(within(dialog).getByRole('button', { name: 'Instalar a versão 0.2.0' })).toBeTruthy();
  });
});
