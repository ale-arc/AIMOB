import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it } from '#test';
import type { RuntimeAppraisal, RuntimeDocument } from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';

/** Abre a bancada, deixa o teste editar e devolve o documento que foi gravado. */
async function editAndSave(document: RuntimeDocument, edit: () => void): Promise<RuntimeDocument> {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'hash',
    updatedAt: '2026-12-10T00:00:00Z',
    document,
  };
  let written: RuntimeDocument | undefined;
  const client = createMemoryClient({
    appraisals: [appraisal],
    overrides: {
      updateAppraisal: async (id, _revision, next) => {
        written = next;
        return { ...appraisal, id, revision: 2, document: next };
      },
    },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  edit();
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));
  await waitFor(() => expect(written).toBeDefined());
  return written!;
}

it('apagar um valor da amostra deixa o valor ausente em vez de gravar zero', async () => {
  const saved = await editAndSave(newDocument(true), () => {
    fireEvent.click(screen.getByRole('button', { name: 'Amostra' }));
    expect(screen.getByRole('rowheader', { name: 'E-1' })).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('E-1 Valor unitário'), { target: { value: '' } });
  });
  expect(saved.sample[0]?.values).toEqual({ area: 60 });
});

it('apagar o valor de um avaliando deixa o valor ausente em vez de gravar zero', async () => {
  const saved = await editAndSave(newDocument(true), () => {
    fireEvent.click(screen.getByRole('button', { name: 'Avaliandos' }));
    fireEvent.change(screen.getByLabelText('Área (m²)'), { target: { value: '' } });
  });
  expect(saved.subjects[0]?.values).toEqual({});
});

it('avaliando sem o valor continua sem a chave depois de digitar e apagar', async () => {
  const saved = await editAndSave(newDocument(), () => {
    fireEvent.click(screen.getByRole('button', { name: 'Avaliandos' }));
    const area = screen.getByLabelText('Área (m²)');
    fireEvent.change(area, { target: { value: '80' } });
    fireEvent.change(area, { target: { value: '' } });
    // Sem outra mudança o documento volta ao original e não há o que confirmar.
    fireEvent.change(screen.getByLabelText('Designação'), { target: { value: 'Sala 12' } });
  });
  expect(saved.subjects[0]).toMatchObject({ designation: 'Sala 12', values: {} });
});

it('valor digitado continua sendo gravado como número', async () => {
  const saved = await editAndSave(newDocument(), () => {
    fireEvent.click(screen.getByRole('button', { name: 'Avaliandos' }));
    fireEvent.change(screen.getByLabelText('Área (m²)'), { target: { value: '80.5' } });
  });
  expect(saved.subjects[0]?.values).toEqual({ area: 80.5 });
});
