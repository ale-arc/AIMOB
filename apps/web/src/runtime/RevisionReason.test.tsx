import { act, fireEvent, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState } from 'react';
import { beforeEach, describe, expect, it, vi } from '#test';
import type { RuntimeAppraisal } from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { changedSteps, documentSections, type JourneyStep } from './journey';
import { webRecoveryStore, type RecoveryStore } from './recovery';
import { Workbench } from './Workbench';
import { suggestedRevisionReason } from './workbench/revision-reason';
import { useDocumentDraft } from './workbench/useDocumentDraft';

const base: RuntimeAppraisal = {
  id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
  revision: 2,
  documentHash: 'hash-revisao-2',
  updatedAt: '2026-12-10T00:00:00Z',
  document: { ...newDocument(true), title: 'Casa Lago Sul' },
};
const previousDocument = { ...base.document, title: 'Casa Lago Norte' };

function mount({
  store = webRecoveryStore(),
  instanceId = 'janela-a',
}: { store?: RecoveryStore; instanceId?: string } = {}) {
  const updateAppraisal = vi.fn(
    async (
      _id: string,
      revision: number,
      document: RuntimeAppraisal['document'],
      _reason: string,
    ) => ({
      ...base,
      revision: revision + 1,
      document,
    }),
  );
  const revision = (number: number, document: RuntimeAppraisal['document']) => ({
    appraisalId: base.id,
    revision: number,
    document,
    documentHash: `hash-${number}`,
    justification: `Motivo da ${number}.`,
    createdAt: '2026-12-09T00:00:00Z',
  });
  const client = createMemoryClient({
    appraisals: [base],
    history: { [base.id]: [revision(2, base.document), revision(1, previousDocument)] },
    overrides: { updateAppraisal, getAppraisal: async () => base },
  });
  function Harness() {
    const [current, setCurrent] = useState(base);
    return (
      <Workbench
        client={client}
        appraisal={current}
        onSaved={setCurrent}
        recoveryStore={store}
        instanceId={instanceId}
        recoveryDebounceMs={5}
      />
    );
  }
  const view = render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Harness />
    </QueryClientProvider>,
  );
  return { updateAppraisal, store, unmount: view.unmount };
}

const open = (step: JourneyStep) => fireEvent.click(screen.getByRole('button', { name: step }));
const reason = () => screen.getByLabelText('Motivo da revisão');
const confirm = () => screen.getByRole('button', { name: 'Confirmar alterações' });
const editTitle = (value: string) =>
  fireEvent.change(screen.getByLabelText('Título'), { target: { value } });

function editConfidence(value: string) {
  open('Modelos');
  fireEvent.change(screen.getByLabelText('Confiança'), { target: { value } });
  open('Caso');
}

async function restore(revision: number) {
  open('Histórico');
  const entry = (await screen.findByText(new RegExp(`Revisão ${revision} ·`))).closest('details')!;
  fireEvent.click(
    within(entry).getByRole('button', { name: 'Preparar restauração como nova revisão' }),
  );
}

async function resume() {
  fireEvent.click(await screen.findByRole('button', { name: 'Retomar rascunho' }));
  await waitFor(() =>
    expect(screen.queryByRole('region', { name: 'Rascunhos recuperáveis' })).toBeNull(),
  );
}

describe('motivo da revisão sugerido', () => {
  beforeEach(() => window.localStorage.clear());

  it('sem alteração sobre a base, não sugere nem habilita a confirmação', () => {
    mount();
    expect(reason()).toHaveValue('');
    expect(confirm()).toBeDisabled();

    editTitle('Outro título');
    expect(reason()).toHaveValue('Alterou: caso.');
    editTitle('Casa Lago Sul');
    expect(reason()).toHaveValue('');
    expect(confirm()).toBeDisabled();
  });

  it('várias seções geram uma revisão só, com um motivo que cita todas', async () => {
    const { updateAppraisal } = mount();
    editTitle('Casa Lago Sul revista');
    editConfidence('0.9');
    expect(reason()).toHaveValue('Alterou: caso, modelos.');

    fireEvent.click(confirm());
    expect(await screen.findByText('AVALIAÇÃO · REVISÃO 3')).toBeInTheDocument();
    expect(updateAppraisal).toHaveBeenCalledTimes(1);
    expect(updateAppraisal.mock.calls[0]).toEqual([
      base.id,
      2,
      { ...base.document, title: 'Casa Lago Sul revista', confidenceLevel: 0.9 },
      'Alterou: caso, modelos.',
    ]);
    // A sugestão seguinte parte da nova base.
    expect(reason()).toHaveValue('');
  });

  it('o texto do avaliador sobrevive a novas alterações e é o confirmado', async () => {
    const { updateAppraisal } = mount();
    editTitle('Casa Lago Sul revista');
    fireEvent.change(reason(), { target: { value: 'Título conforme a matrícula.' } });
    editConfidence('0.9');
    expect(reason()).toHaveValue('Título conforme a matrícula.');

    fireEvent.click(confirm());
    await waitFor(() => expect(updateAppraisal).toHaveBeenCalledTimes(1));
    expect(updateAppraisal.mock.calls[0]?.at(3)).toBe('Título conforme a matrícula.');
  });

  it('apagar a sugestão deixa o campo vazio, sem ela voltar durante a redação', () => {
    mount();
    editTitle('Casa Lago Sul revista');
    fireEvent.change(reason(), { target: { value: '' } });
    expect(reason()).toHaveValue('');
  });

  it('a recuperação preserva o motivo escrito e refaz a sugestão não editada', async () => {
    const first = mount();
    editTitle('Casa Lago Sul revista');
    await screen.findByText(/Recuperação local gravada em/);
    first.unmount();

    const second = mount({ store: first.store, instanceId: 'janela-b' });
    await resume();
    expect(reason()).toHaveValue('Alterou: caso.');
    fireEvent.change(reason(), { target: { value: 'Título conforme a matrícula.' } });
    await waitFor(() =>
      expect(first.store.list(base.id)[0]?.revisionReason.written).toBe('Título conforme a matrícula.'),
    );
    second.unmount();

    mount({ store: first.store, instanceId: 'janela-c' });
    await resume();
    expect(reason()).toHaveValue('Título conforme a matrícula.');
  });

  it('restaurar pede justificativa profissional sem sugerir, também depois da recuperação', async () => {
    const first = mount();
    editTitle('Casa Lago Sul revista');
    await restore(1);
    const label = 'Justificativa profissional da restauração';
    expect(screen.getByLabelText(label)).toHaveValue('');
    editConfidence('0.9');
    expect(screen.getByLabelText(label)).toHaveValue('');
    await waitFor(() => expect(first.store.list(base.id)[0]?.revisionReason.restoring).toBe(true));
    first.unmount();

    mount({ store: first.store, instanceId: 'janela-b' });
    await resume();
    expect(screen.getByLabelText(label)).toHaveValue('');
  });

  it('desfeita a edição, o campo esvaziado volta a receber sugestão e o texto escrito fica', () => {
    mount();
    editTitle('Casa Lago Sul revista');
    fireEvent.change(reason(), { target: { value: '' } });
    editTitle('Casa Lago Sul');
    editTitle('Casa Lago Sul revista');
    expect(reason()).toHaveValue('Alterou: caso.');

    fireEvent.change(reason(), { target: { value: 'Título conforme a matrícula.' } });
    editTitle('Casa Lago Sul');
    expect(reason()).toHaveValue('Título conforme a matrícula.');
  });

  it('refazer a restauração guarda a justificativa; desfazê-la volta ao motivo comum', async () => {
    mount();
    const label = 'Justificativa profissional da restauração';
    await restore(1);
    fireEvent.change(screen.getByLabelText(label), { target: { value: 'Lançamento por engano.' } });
    await restore(1);
    expect(screen.getByLabelText(label)).toHaveValue('Lançamento por engano.');

    fireEvent.change(screen.getByLabelText(label), { target: { value: '' } });
    editTitle('Casa Lago Sul');
    expect(reason()).toHaveValue('');
    editTitle('Casa Lago Sul revista');
    expect(reason()).toHaveValue('Alterou: caso.');
  });

  it('a escolha em busca parcial acompanha a sugestão das seções alteradas', () => {
    const { result } = renderHook(() => useDocumentDraft(base));
    act(() => {
      result.current.change({ confidenceLevel: 0.9 });
      result.current.choosePartialSearch('Escolha em busca parcial.');
    });
    expect(result.current.reason).toBe('Alterou: modelos. Escolha em busca parcial.');
    act(() => result.current.change({ title: 'Outro título' }));
    expect(result.current.reason).toBe('Alterou: caso, modelos. Escolha em busca parcial.');
  });

  it('a escolha em busca parcial entra no motivo sem apagar o que o avaliador escreveu', () => {
    const { result } = renderHook(() => useDocumentDraft(base));
    act(() => result.current.writeReason('Modelo conferido em reunião.'));
    act(() => result.current.choosePartialSearch('Escolha em busca parcial.'));
    expect(result.current.reason).toBe('Modelo conferido em reunião.\nEscolha em busca parcial.');
    expect(result.current.dirty).toBe(true);
  });

  it('restaurar a própria revisão vigente não altera nada nem pede justificativa', async () => {
    mount();
    await restore(2);
    expect(reason()).toHaveValue('');
    expect(confirm()).toBeDisabled();
    editTitle('Casa Lago Sul revista');
    expect(reason()).toHaveValue('Alterou: caso.');
  });
});

describe('texto sugerido', () => {
  const steps = Object.keys(documentSections) as JourneyStep[];

  it('cumpre a régua do núcleo com qualquer seção e com todas', () => {
    for (const changed of [...steps.map(step => [step]), steps]) {
      const length = suggestedRevisionReason(changed).replace(/\s/g, '').length;
      expect(length).toBeGreaterThanOrEqual(10);
      expect(length).toBeLessThanOrEqual(4000);
    }
  });

  it('nomeia a etapa das configurações de renda e custo', () => {
    const changed = { ...base.document, methodJustification: 'Método comparativo.' };
    expect(suggestedRevisionReason(changedSteps(base.document, changed))).toBe('Alterou: modelos.');
    expect(documentSections.Modelos).toContain('incomeSchedule');
    expect(documentSections.Modelos).toContain('costComposition');
  });
});
