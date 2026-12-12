import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useState } from 'react';
import { describe, expect, it, vi } from '#test';
import type { RuntimeAppraisal } from '@aimob/contracts';
import { AimobClientError, createMemoryClient, type AimobClient } from '../client';
import { newDocument } from './document';
import { recoveryDraft, webRecoveryStore, type RecoveryStore } from './recovery';
import { Workbench } from './Workbench';
import { unwrittenReason } from './workbench/revision-reason';

const base: RuntimeAppraisal = {
  id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
  revision: 2,
  documentHash: 'hash-revisao-2',
  updatedAt: '2026-12-10T00:00:00Z',
  document: { ...newDocument(true), title: 'Casa Lago Sul' },
};

function mount({
  client,
  store = webRecoveryStore(),
  instanceId = 'janela-a',
  appraisal = base,
}: {
  client: AimobClient;
  store?: RecoveryStore;
  instanceId?: string;
  appraisal?: RuntimeAppraisal;
}) {
  function Harness() {
    const [current, setCurrent] = useState(appraisal);
    return (
      <Workbench
        key={current.id}
        client={client}
        appraisal={current}
        onSaved={setCurrent}
        recoveryStore={store}
        instanceId={instanceId}
        recoveryDebounceMs={5}
      />
    );
  }
  return render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Harness />
    </QueryClientProvider>,
  );
}

/** Atos profissionais e revisões: a navegação e a recuperação nunca os disparam. */
function spiedClient(overrides: Partial<AimobClient> = {}) {
  const acts = {
    updateAppraisal: vi.fn(),
    runMethod: vi.fn(),
    recordDecision: vi.fn(),
    recordFramingReview: vi.fn(),
    generateReportDocx: vi.fn(),
  };
  const client = createMemoryClient({ appraisals: [base], overrides: { ...acts, ...overrides } });
  return { client, acts };
}

const titleInput = () => screen.getByLabelText('Título') as HTMLInputElement;

describe('fluxo guiado com rascunho recuperável', () => {
  it('grava a recuperação após a pausa, sem criar revisão nem ato profissional', async () => {
    const { client, acts } = spiedClient();
    const store = webRecoveryStore();
    mount({ client, store });

    fireEvent.change(titleInput(), { target: { value: 'Casa Lago Sul — vistoria' } });
    expect(await screen.findByText(/Recuperação local gravada em/)).toBeInTheDocument();

    const [draft] = store.list(base.id);
    expect(draft).toMatchObject({
      baseRevision: 2,
      baseHash: 'hash-revisao-2',
      instanceId: 'janela-a',
      revisionReason: unwrittenReason,
    });
    expect(draft!.document.title).toBe('Casa Lago Sul — vistoria');
    for (const act of Object.values(acts)) expect(act).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Caso' }).nextElementSibling).toHaveTextContent(
      'Em edição',
    );
  });

  it('ao reabrir, oferece o rascunho com a base declarada e só prepara a edição', async () => {
    const store = webRecoveryStore();
    store.save(
      recoveryDraft(
        { appraisalId: base.id, instanceId: 'janela-anterior', baseRevision: 2, baseHash: 'hash-revisao-2' },
        {
          document: { ...base.document, title: 'Título recuperado' },
          revisionReason: { ...unwrittenReason, written: 'Motivo recuperado.' },
          decisionReason: 'Fundamento da adoção em redação.',
          panels: {},
        },
        new Date(),
      ),
    );
    const { client, acts } = spiedClient({
      getAppraisal: async () => base,
    });
    mount({ client, store, instanceId: 'janela-nova' });

    const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
    expect(offers).toHaveTextContent('sobre a revisão 2 (hash hash-revisao).');
    expect(offers).toHaveTextContent('A base de origem continua atual.');
    expect(offers).toHaveTextContent('Seções que o rascunho substitui na edição: Caso.');
    expect(titleInput().value).toBe('Casa Lago Sul');

    fireEvent.click(within(offers).getByRole('button', { name: 'Retomar rascunho' }));
    await waitFor(() => expect(titleInput().value).toBe('Título recuperado'));
    expect(screen.getByLabelText('Motivo da revisão')).toHaveValue('Motivo recuperado.');
    expect(screen.getByRole('button', { name: 'Confirmar alterações' })).toBeEnabled();
    expect(screen.queryByRole('region', { name: 'Rascunhos recuperáveis' })).toBeNull();
    // A cópia passou para esta janela antes de a de origem sair.
    expect(store.list(base.id).map(item => item.instanceId)).toEqual(['janela-nova']);
    for (const act of Object.values(acts)) expect(act).not.toHaveBeenCalled();
  });

  it('mostra que a base mudou e reconsulta o núcleo antes de retomar', async () => {
    const store = webRecoveryStore();
    store.save(
      recoveryDraft(
        { appraisalId: base.id, instanceId: 'janela-b', baseRevision: 1, baseHash: 'hash-revisao-1' },
        { document: { ...base.document, title: 'Sobre base antiga' }, revisionReason: unwrittenReason, decisionReason: '', panels: {} },
        new Date(),
      ),
    );
    const advanced = { ...base, revision: 3, documentHash: 'hash-revisao-3' };
    const { client } = spiedClient({ getAppraisal: async () => advanced });
    mount({ client, store });

    const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
    expect(offers).toHaveTextContent('A base mudou: a revisão atual é 2');
    const resume = within(offers).getByRole('button', { name: 'Retomar sobre a revisão atual' });
    expect(resume).toBeDisabled();
    fireEvent.click(within(offers).getByRole('checkbox'));
    fireEvent.click(resume);

    expect(await screen.findByText(/avançou para a revisão 3/)).toBeInTheDocument();
    expect(titleInput().value).toBe('Casa Lago Sul');
    expect(screen.getByText('AVALIAÇÃO · REVISÃO 3')).toBeInTheDocument();
    expect(store.list(base.id)).toHaveLength(1);
  });

  it('retomar sobre base antiga mantém declarada a base de origem até a confirmação', async () => {
    const store = webRecoveryStore();
    store.save(
      recoveryDraft(
        { appraisalId: base.id, instanceId: 'janela-b', baseRevision: 1, baseHash: 'hash-revisao-1' },
        { document: { ...base.document, title: 'Sobre base antiga' }, revisionReason: unwrittenReason, decisionReason: '', panels: {} },
        new Date(),
      ),
    );
    const { client } = spiedClient({ getAppraisal: async () => base });
    mount({ client, store, instanceId: 'janela-nova' });

    const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
    fireEvent.click(within(offers).getByRole('checkbox'));
    fireEvent.click(within(offers).getByRole('button', { name: 'Retomar sobre a revisão atual' }));
    await waitFor(() => expect(titleInput().value).toBe('Sobre base antiga'));

    fireEvent.change(titleInput(), { target: { value: 'Sobre base antiga, revisado' } });
    await waitFor(() =>
      expect(store.list(base.id)[0]?.document.title).toBe('Sobre base antiga, revisado'),
    );
    expect(store.list(base.id)).toEqual([
      expect.objectContaining({ instanceId: 'janela-nova', baseRevision: 1, baseHash: 'hash-revisao-1' }),
    ]);
  });

  it('recusa de revisão obsoleta mantém o documento e a recuperação local', async () => {
    const store = webRecoveryStore();
    const { client } = spiedClient({
      updateAppraisal: async () => {
        throw new AimobClientError('A revisão esperada não é mais a atual.', 'conflict');
      },
    });
    mount({ client, store });

    fireEvent.change(titleInput(), { target: { value: 'Edição recusada' } });
    await screen.findByText(/Recuperação local gravada em/);
    fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));

    expect(await screen.findByText('A revisão esperada não é mais a atual.')).toBeInTheDocument();
    expect(titleInput().value).toBe('Edição recusada');
    expect(store.list(base.id)[0]?.document.title).toBe('Edição recusada');
  });

  it('confirmar conserva etapa, avaliando e execução e libera a recuperação', async () => {
    const store = webRecoveryStore();
    const client = createMemoryClient({ appraisals: [base] });
    mount({ client, store });

    fireEvent.click(screen.getByRole('button', { name: 'Modelos' }));
    fireEvent.change(screen.getByLabelText('Confiança'), { target: { value: '0.9' } });
    await screen.findByText(/Recuperação local gravada em/);
    fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));

    expect(await screen.findByText('AVALIAÇÃO · REVISÃO 3')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Modelos' })).toHaveAttribute('aria-current', 'step');
    expect(screen.getByLabelText('Confiança')).toHaveValue('0.9');
    expect(store.list(base.id)).toEqual([]);
  });

  it('uma pendência leva ao campo de origem', async () => {
    const { client } = spiedClient();
    mount({ client, appraisal: { ...base, document: { ...base.document, title: '' } } });

    fireEvent.click(screen.getByRole('button', { name: 'Avaliandos' }));
    const list = screen.getByRole('list', { name: 'Pendências da avaliação' });
    fireEvent.click(within(list).getByRole('button', { name: 'Caso: Informe o título da avaliação.' }));

    expect(screen.getByRole('button', { name: 'Caso' })).toHaveAttribute('aria-current', 'step');
    await waitFor(() => expect(titleInput()).toHaveFocus());
  });

  it('a pendência do laudo leva à escolha da modalidade, o único caminho de geração', async () => {
    const subject = base.document.subjects[0]!;
    const client = createMemoryClient({
      appraisals: [base],
      executions: {
        [base.id]: [
          {
            id: '4a77d372-31db-4129-8761-0dcb4a8419ff',
            appraisalId: base.id,
            revision: base.revision,
            method: 'regression',
            status: 'completed',
            inputHash: 'input-hash',
            snapshotHash: 'snapshot-hash',
            resultHash: 'result-hash',
            error: null,
            createdAt: '2026-12-10T00:00:00Z',
            result: null,
          },
        ],
      },
      decisions: {
        [base.id]: [
          {
            id: '9d3c2b1a-0f9e-4d8c-b7a6-5e4f3d2c1b0a',
            executionId: '4a77d372-31db-4129-8761-0dcb4a8419ff',
            subjectId: subject.id,
            hash: 'dec',
            document: {
              executionId: '4a77d372-31db-4129-8761-0dcb4a8419ff',
              subjectId: subject.id,
              subject: { designation: subject.designation },
              value: '6600',
              unit: 'R$/m²',
              justification: 'Arbitrado.',
            },
          },
        ],
      },
    });
    mount({ client });

    const list = await screen.findByRole('list', { name: 'Pendências da avaliação' });
    fireEvent.click(
      await within(list).findByRole('button', { name: 'Laudo: Há decisão registrada sem laudo gerado.' }),
    );

    expect(screen.getByRole('button', { name: 'Laudo' })).toHaveAttribute('aria-current', 'step');
    const modality = screen.getByRole('group', { name: 'Modalidade do laudo' });
    await waitFor(() => expect(modality).toHaveFocus());
    expect(screen.getAllByRole('button', { name: 'Gerar laudo DOCX' })).toHaveLength(1);
    expect(within(modality).getByRole('button', { name: 'Gerar laudo DOCX' })).toBeInTheDocument();
  });

  it('armazenamento recusado avisa e mantém a edição e a confirmação disponíveis', async () => {
    const { client } = spiedClient();
    const refused = webRecoveryStore(() => {
      throw new DOMException('negado', 'SecurityError');
    });
    mount({ client, store: refused });

    fireEvent.change(titleInput(), { target: { value: 'Somente em memória' } });
    expect(await screen.findByText(/A recuperação local não está disponível/)).toHaveAttribute(
      'role',
      'alert',
    );
    expect(titleInput().value).toBe('Somente em memória');
    expect(screen.getByRole('button', { name: 'Confirmar alterações' })).toBeEnabled();
  });

  it('rascunho gravado por outra janela aparece como oferta, sem substituir esta edição', async () => {
    const store = webRecoveryStore();
    const { client } = spiedClient();
    mount({ client, store });
    fireEvent.change(titleInput(), { target: { value: 'Edição desta janela' } });
    await screen.findByText(/Recuperação local gravada em/);

    store.save(
      recoveryDraft(
        { appraisalId: base.id, instanceId: 'janela-b', baseRevision: 2, baseHash: 'hash-revisao-2' },
        { document: { ...base.document, title: 'Edição da outra janela' }, revisionReason: unwrittenReason, decisionReason: '', panels: {} },
        new Date(),
      ),
    );
    window.dispatchEvent(new StorageEvent('storage', { key: `aimob.recovery.v2:${base.id}:janela-b` }));

    const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
    expect(offers).toHaveTextContent('sobre a revisão 2');
    expect(within(offers).getByRole('button', { name: 'Retomar rascunho' })).toBeDisabled();
    expect(titleInput().value).toBe('Edição desta janela');
    expect(store.list(base.id).map(item => item.instanceId).sort()).toEqual(['janela-a', 'janela-b']);
  });

  it('preserva a última edição ao fechar a janela, sem esperar a pausa', () => {
    const store = webRecoveryStore();
    const { client } = spiedClient();
    render(
      <QueryClientProvider client={new QueryClient()}>
        <Workbench
          client={client}
          appraisal={base}
          onSaved={() => {}}
          recoveryStore={store}
          instanceId="janela-a"
          recoveryDebounceMs={60_000}
        />
      </QueryClientProvider>,
    );
    fireEvent.change(titleInput(), { target: { value: 'Antes de fechar' } });
    expect(store.list(base.id)).toEqual([]);

    window.dispatchEvent(new Event('pagehide'));
    expect(store.list(base.id)[0]?.document.title).toBe('Antes de fechar');
  });
});
