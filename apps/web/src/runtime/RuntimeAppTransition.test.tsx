import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it, vi } from '#test';
import { AimobClientError, createMemoryClient } from '../client';
import { newDocument } from './document';
import { webRecoveryStore, type RecoveryStore } from './recovery';
import { RuntimeApp } from './RuntimeApp';

const first = {
  id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
  revision: 1,
  documentHash: 'hash-a',
  updatedAt: '2026-12-10T10:00:00Z',
  document: { ...newDocument(true), title: 'Casa Lago Sul' },
};
const second = {
  id: '4b0b4a2e-8f1f-4f3a-9a77-1f1b8f0d7b10',
  revision: 1,
  documentHash: 'hash-b',
  updatedAt: '2026-12-10T11:00:00Z',
  document: { ...newDocument(true), title: 'Apartamento Asa Norte' },
};

async function editFirst(store: RecoveryStore, overrides = {}) {
  const client = createMemoryClient({ appraisals: [first, second], overrides });
  render(<RuntimeApp client={client} recoveryStore={store} />);
  fireEvent.click(await screen.findByRole('button', { name: /Casa Lago Sul/ }));
  fireEvent.change(await screen.findByLabelText('Título'), { target: { value: 'Casa Lago Sul (editada)' } });
  fireEvent.click(screen.getByRole('button', { name: /Apartamento Asa Norte/ }));
  return screen.findByRole('dialog', { name: 'Alterações locais pendentes' });
}

describe('troca de avaliação com alterações locais', () => {
  it('cancelar mantém a avaliação aberta com a edição', async () => {
    const dialog = await editFirst(webRecoveryStore());
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancelar' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.getByLabelText('Título')).toHaveValue('Casa Lago Sul (editada)');
  });

  it('confirmação recusada não conclui a navegação', async () => {
    const store = webRecoveryStore();
    const updateAppraisal = vi.fn().mockRejectedValue(new AimobClientError('Revisão obsoleta.', 'conflict'));
    const dialog = await editFirst(store, { updateAppraisal });

    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar revisão e continuar' }));
    expect(await within(dialog).findByText(/A revisão não foi confirmada/)).toBeInTheDocument();
    expect(updateAppraisal).toHaveBeenCalledTimes(1);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancelar' }));
    expect(screen.getByRole('heading', { name: 'Casa Lago Sul (editada)' })).toBeInTheDocument();
  });

  it('confirmação aceita cria a revisão e segue para a outra avaliação', async () => {
    const dialog = await editFirst(webRecoveryStore());
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar revisão e continuar' }));
    expect(await screen.findByRole('heading', { name: 'Apartamento Asa Norte' })).toBeInTheDocument();
    expect(await screen.findByText(/Revisão 2/)).toBeInTheDocument();
  });

  it('preservar grava a recuperação e a oferece ao voltar', async () => {
    const store = webRecoveryStore();
    const dialog = await editFirst(store);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Preservar recuperação e continuar' }));

    expect(await screen.findByRole('heading', { name: 'Apartamento Asa Norte' })).toBeInTheDocument();
    expect(store.list(first.id)[0]?.document.title).toBe('Casa Lago Sul (editada)');

    fireEvent.click(screen.getByRole('button', { name: /Casa Lago Sul/ }));
    const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
    expect(offers).toHaveTextContent('sobre a revisão 1');
    expect(screen.getByLabelText('Título')).toHaveValue('Casa Lago Sul');

    // Uma edição nova, antes de decidir sobre a oferta, não regrava o rascunho preservado.
    fireEvent.change(screen.getByLabelText('Título'), { target: { value: 'Outra edição' } });
    window.dispatchEvent(new Event('pagehide'));
    expect(store.list(first.id).map(draft => draft.document.title).sort()).toEqual([
      'Casa Lago Sul (editada)',
      'Outra edição',
    ]);
  });

  it('descartar devolve a edição à revisão confirmada, mesmo que a saída não aconteça', async () => {
    const store = webRecoveryStore();
    const inspectBackup = vi.fn().mockResolvedValue({ selected: false });
    const client = createMemoryClient({ appraisals: [first], overrides: { inspectBackup } });
    render(<RuntimeApp client={client} recoveryStore={store} />);
    fireEvent.click(await screen.findByRole('button', { name: /Casa Lago Sul/ }));
    fireEvent.change(await screen.findByLabelText('Título'), { target: { value: 'Descartável' } });
    fireEvent.click(screen.getByRole('button', { name: 'Restaurar backup' }));

    const dialog = await screen.findByRole('dialog', { name: 'Alterações locais pendentes' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Descartar alterações e continuar' }));

    await waitFor(() => expect(inspectBackup).toHaveBeenCalled());
    expect(screen.getByLabelText('Título')).toHaveValue('Casa Lago Sul');
    expect(screen.getByRole('button', { name: 'Confirmar alterações' })).toBeDisabled();
    expect(store.list(first.id)).toEqual([]);
  });

  it('descartar remove a recuperação desta janela e segue', async () => {
    const store = webRecoveryStore();
    const dialog = await editFirst(store);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Descartar alterações e continuar' }));

    expect(await screen.findByRole('heading', { name: 'Apartamento Asa Norte' })).toBeInTheDocument();
    await waitFor(() => expect(store.list(first.id)).toEqual([]));
  });

  it('preservação impossível avisa e não sai da avaliação', async () => {
    const refused = webRecoveryStore(() => null);
    const dialog = await editFirst(refused);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Preservar recuperação e continuar' }));
    expect(within(dialog).getByRole('alert')).toHaveTextContent(/não está disponível/);
    expect(screen.getByRole('heading', { name: 'Casa Lago Sul (editada)' })).toBeInTheDocument();
  });

  it('excluir a avaliação remove sua recuperação local', async () => {
    const store = webRecoveryStore();
    const client = createMemoryClient({ appraisals: [first] });
    render(<RuntimeApp client={client} recoveryStore={store} />);
    fireEvent.click(await screen.findByRole('button', { name: /Casa Lago Sul/ }));
    fireEvent.change(await screen.findByLabelText('Título'), { target: { value: 'Rascunho' } });
    window.dispatchEvent(new Event('pagehide'));
    expect(store.list(first.id)).toHaveLength(1);

    fireEvent.click(screen.getByRole('button', { name: 'Excluir avaliação' }));
    const dialog = await screen.findByRole('dialog', { name: 'Excluir avaliação?' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir definitivamente' }));
    await screen.findByText('Nenhuma avaliação cadastrada.');
    expect(store.list(first.id)).toEqual([]);
  });
});
