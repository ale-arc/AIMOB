import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it, vi } from '#test';
import type { RuntimeAppraisal, RuntimeExecution } from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';

it('restaura o documento completo pelo histórico, inclusive a ausência dos campos opcionais', async () => {
  const legacy = newDocument(true);
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 2,
    documentHash: 'current-hash',
    updatedAt: '2026-10-03T00:00:00Z',
    document: {
      ...legacy,
      requester: {
        name: 'Solicitante recente',
        identification: 'Documento recente',
        contact: '',
      },
      marketDiagnosis: {
        text: 'Diagnóstico recente',
        subjectIds: [legacy.subjects[0]!.id],
      },
      sharedAssumptions: {
        text: 'Pressupostos recentes',
        subjectIds: [legacy.subjects[0]!.id],
      },
      sharedLimitations: {
        text: 'Limitações recentes',
        subjectIds: [legacy.subjects[0]!.id],
      },
      evidence: [],
    },
  };

  let written: unknown;
  const client = createMemoryClient({
    appraisals: [appraisal],
    history: {
      [appraisal.id]: [
        {
          appraisalId: appraisal.id,
          revision: 1,
          document: legacy,
          documentHash: 'old-hash',
          justification: 'Revisão anterior sem dossiê.',
          createdAt: '2026-10-02T00:00:00Z',
        },
      ],
    },
    overrides: {
      updateAppraisal: async (id, expectedRevision, document, justification) => {
        written = { expectedRevision, justification, document };
        return {
          ...appraisal,
          id,
          revision: 3,
          document,
        };
      },
    },
  });

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Histórico' }));
  fireEvent.click(await screen.findByRole('button', { name: 'Preparar restauração como nova revisão' }));
  // Restaurar é decisão material: o campo pede a justificativa e não sugere texto.
  const justification = screen.getByLabelText('Justificativa profissional da restauração');
  expect(justification).toHaveValue('');
  fireEvent.change(justification, { target: { value: 'Dossiê recente lançado por engano.' } });
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));

  await waitFor(() => expect(written).toBeDefined());
  expect(written).toEqual({
    expectedRevision: 2,
    justification: 'Dossiê recente lançado por engano.',
    document: legacy,
  });
});

it('marca a revisão divergente do selo como incidente no histórico e deixa restaurar as outras', async () => {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 2,
    documentHash: 'current-hash',
    updatedAt: '2026-10-03T00:00:00Z',
    document: { ...newDocument(true), title: 'Apartamento Asa Sul' },
  };
  const revision = (number: number, title: string, justification: string) => ({
    appraisalId: appraisal.id,
    revision: number,
    document: { ...newDocument(true), title },
    documentHash: `hash-${number}`,
    justification,
    createdAt: '2026-10-02T00:00:00Z',
  });
  const client = createMemoryClient({
    appraisals: [appraisal],
    history: {
      [appraisal.id]: [
        revision(2, 'Apartamento Asa Sul', 'Título revisto.'),
        revision(1, 'Casa Adulterada', 'Justificativa adulterada.'),
      ],
    },
    revisionIntegrityIncidents: { [appraisal.id]: [1] },
  });

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Histórico' }));

  const incident = await screen.findByRole('note', { name: 'Incidente de integridade da revisão 1' });
  expect(incident).toHaveTextContent('Integridade da revisão 1 divergente do selo.');
  // Nada do conteúdo lido aparece, e o incidente não abre nem restaura.
  expect(screen.queryByText(/Justificativa adulterada/)).toBeNull();
  expect(screen.queryByText(/Casa Adulterada/)).toBeNull();
  expect(within(incident).queryByRole('button')).toBeNull();
  expect(incident.closest('details')).toBeNull();
  // A revisão íntegra continua no histórico com a restauração.
  expect(screen.getByText(/Revisão 2 · Título revisto\./)).toBeInTheDocument();
  expect(
    screen.getAllByRole('button', { name: 'Preparar restauração como nova revisão' }),
  ).toHaveLength(1);
});

it('registra a justificativa da escolha do método no documento do caso (10.1 g)', async () => {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'current-hash',
    updatedAt: '2026-11-21T00:00:00Z',
    document: newDocument(true),
  };
  let written: RuntimeAppraisal['document'] | undefined;
  const client = createMemoryClient({
    appraisals: [appraisal],
    overrides: {
      updateAppraisal: async (id, _expectedRevision, document) => {
        written = document;
        return { ...appraisal, id, revision: 2, document };
      },
    },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Modelos' }));
  fireEvent.change(
    screen.getByLabelText('Justificativa da escolha do método e do procedimento (NBR 14653-2, 10.1 g)'),
    { target: { value: 'Mercado com dados suficientes para inferência estatística.' } },
  );
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar alterações' }));

  await waitFor(() => expect(written).toBeDefined());
  expect(written?.methodJustification).toBe('Mercado com dados suficientes para inferência estatística.');
});

it('pré-preenche o responsável técnico pelo perfil local, gera laudo DOCX e aciona abrir/salvar como', async () => {
  const doc = newDocument(true);
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'current-hash',
    updatedAt: '2026-11-21T00:00:00Z',
    document: doc,
  };
  const executionId = '4a77d372-31db-4129-8761-0dcb4a8419ff';
  const execution: RuntimeExecution = {
    id: executionId,
    appraisalId: appraisal.id,
    revision: 1,
    method: 'regression',
    status: 'completed',
    inputHash: 'input-hash',
    snapshotHash: 'snapshot-hash',
    resultHash: 'result-hash',
    error: null,
    createdAt: '2026-11-21T00:00:00Z',
    result: null,
  };

  const openReportSpy = vi.fn(async (reportId: string) => ({
    path: `preview/${reportId}.docx`,
    fileName: `aimob-laudo-${reportId.slice(0, 8)}.docx`,
    mediaType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    sha256: 'a'.repeat(64),
    sizeBytes: 2048,
  }));
  const exportReportSpy = vi.fn(async (reportId: string) => ({
    exported: true,
    path: `C:/Exports/aimob-laudo-${reportId.slice(0, 8)}.docx`,
    sha256: 'a'.repeat(64),
    sizeBytes: 2048,
  }));

  const client = createMemoryClient({
    profile: {
      evaluatorName: 'Ana Mendes',
      professionalRegistration: 'CREA-DF 12345/D',
      officeName: 'Mendes Engenharia',
      city: 'Brasília',
      updatedAt: '2026-11-21T00:00:00Z',
    },
    appraisals: [appraisal],
    executions: { [appraisal.id]: [execution] },
    overrides: {
      openReportDocx: openReportSpy,
      exportReportDocx: exportReportSpy,
      // O que o núcleo responde para uma decisão sem enquadramento: o completo pendente, o
      // simplificado liberado.
      reportReadiness: async (_appraisalId, _decisionId, reportKind) =>
        reportKind === 'full'
          ? {
              modality: reportKind,
              profiles: [],
              requirements: [
                {
                  id: 'specification',
                  label: 'Especificação da avaliação',
                  references: [],
                  state: 'pending',
                  reason: 'enquadramento profissional não registrado para esta decisão',
                  target: { kind: 'framing' },
                },
              ],
              refusals: [],
              canGenerate: false,
            }
          : { modality: reportKind, profiles: [], requirements: [], refusals: [], canGenerate: true },
    },
  });

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench
        client={client}
        appraisal={appraisal}
        profile={{
          evaluatorName: 'Ana Mendes',
          professionalRegistration: 'CREA-DF 12345/D',
          officeName: 'Mendes Engenharia',
          city: 'Brasília',
          updatedAt: '2026-11-21T00:00:00Z',
        }}
        onSaved={() => {}}
      />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
  await waitFor(() =>
    expect(screen.getByRole('option', { name: /Regressão · revisão 1/ })).toBeInTheDocument(),
  );

  expect(screen.getByLabelText('Responsável técnico')).toHaveValue('Ana Mendes');
  expect(screen.getByLabelText('Registro profissional')).toHaveValue('CREA-DF 12345/D');

  fireEvent.change(screen.getByLabelText('Valor adotado (R$/m²)'), {
    target: { value: '6.500,00' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa da adoção'), {
    target: { value: 'Valor adotado conforme mediana saneada da amostra.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar decisão' }));

  await screen.findByText(/Decisão registrada:/);

  // Completo sem enquadramento: item pendente e geração bloqueada; o simplificado é permitido.
  await screen.findByText('enquadramento profissional não registrado para esta decisão');
  expect(screen.getByRole('button', { name: 'Gerar laudo DOCX' })).toBeDisabled();
  fireEvent.click(screen.getByLabelText('Simplificado'));
  // Compara um booleano: um matcher de elemento que falha dentro de waitFor formata o documento
  // inteiro do happy-dom e consome o prazo da espera.
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Gerar laudo DOCX' }).hasAttribute('disabled')).toBe(false),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Gerar laudo DOCX' }));

  const openButton = await screen.findByRole('button', { name: 'Abrir no sistema' });
  expect(screen.getAllByText('Simplificado').length).toBeGreaterThan(1);
  const saveAsButton = screen.getByRole('button', { name: 'Salvar como' });

  fireEvent.click(openButton);
  await waitFor(() => expect(openReportSpy).toHaveBeenCalledTimes(1));

  fireEvent.click(saveAsButton);
  await waitFor(() => expect(exportReportSpy).toHaveBeenCalledTimes(1));
});

it('exclui e restaura pela amostra com diálogo, sem caixa do navegador, recusando justificativa curta', () => {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'current-hash',
    updatedAt: '2026-12-10T00:00:00Z',
    document: newDocument(true),
  };
  const prompt = vi.fn();
  vi.stubGlobal('prompt', prompt);
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={createMemoryClient({ appraisals: [appraisal] })} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Amostra' }));
  fireEvent.click(screen.getAllByRole('button', { name: 'Excluir do modelo' })[0]!);
  const dialog = screen.getByRole('dialog');
  fireEvent.change(within(dialog).getByLabelText('Justificativa de E-1'), {
    target: { value: 'curto' },
  });
  fireEvent.click(within(dialog).getByLabelText('Confirmo a exclusão de E-1'));
  fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir 1 elemento' }));
  expect(within(dialog).getByRole('alert').textContent).toContain('ao menos 10');
  fireEvent.change(within(dialog).getByLabelText('Justificativa de E-1'), {
    target: { value: 'Oferta repetida de outro anunciante.' },
  });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Excluir 1 elemento' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(screen.getByRole('button', { name: 'Restaurar' })).toBeTruthy();
  expect(screen.getByText('Alterações ainda não confirmadas', { exact: false })).toBeTruthy();
  expect(prompt).not.toHaveBeenCalled();
  vi.unstubAllGlobals();
});
