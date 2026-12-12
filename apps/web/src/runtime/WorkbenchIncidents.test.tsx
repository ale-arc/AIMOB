import { fireEvent, render, screen, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it } from '#test';
import type {
  FactorSourceRecord,
  FramingReview,
  RuntimeAppraisal,
  RuntimeExecution,
} from '@aimob/contracts';
import {
  createMemoryClient,
  type DecisionRecord,
  type MemoryClientOptions,
  type ReportRecord,
} from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';

// Item divergente do selo nas listas da bancada (#115, #75, #132): aparece marcado, sem ação e sem
// conteúdo, e os demais continuam disponíveis.

const document = newDocument(true);
const subjectId = document.subjects[0]!.id;
const appraisal: RuntimeAppraisal = {
  id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
  revision: 1,
  documentHash: 'current-hash',
  updatedAt: '2026-12-11T00:00:00Z',
  document,
};
const SOUND = '4a77d372-31db-4129-8761-0dcb4a8419ff';
const DIVERGENT = '5b88e483-42ec-4a3a-9872-1edc5b9520aa';

function open(tab: string, options: MemoryClientOptions) {
  const client = createMemoryClient({ appraisals: [appraisal], ...options });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: tab }));
}

function execution(id: string, method: RuntimeExecution['method'], revision = 1): RuntimeExecution {
  return {
    id,
    appraisalId: appraisal.id,
    revision,
    method,
    status: 'completed',
    inputHash: 'input-hash',
    snapshotHash: 'snapshot-hash',
    engineVersion: '0.1.0',
    result: null,
    resultHash: 'result-hash',
    error: null,
    createdAt: '2026-12-11T00:00:00Z',
    completedAt: '2026-12-11T00:00:00Z',
  } as RuntimeExecution;
}

it('a execução divergente do selo aparece marcada e fora da escolha', async () => {
  open('Resultado', {
    executions: {
      [appraisal.id]: [execution(DIVERGENT, 'regression'), execution(SOUND, 'model-search')],
    },
    integrityIncidents: [DIVERGENT],
  });

  const incident = await screen.findByRole('note', {
    name: 'Incidente de integridade da execução 5b88e483',
  });
  expect(incident).toHaveTextContent('O resultado não corresponde ao hash da execução.');
  expect(within(incident).queryByRole('button')).toBeNull();
  const choice = screen.getByRole('combobox', { name: 'Execução' });
  const values = within(choice)
    .getAllByRole('option')
    .map(option => (option as HTMLOptionElement).value);
  expect(values).toEqual(['', SOUND]);
  // A regressão divergente não vira a execução selecionada por omissão.
  expect(choice).toHaveValue('');
});

it('a execução sobre a revisão divergente também é incidente', async () => {
  open('Resultado', {
    executions: { [appraisal.id]: [execution(DIVERGENT, 'regression')] },
    revisionIntegrityIncidents: { [appraisal.id]: [1] },
  });

  expect(
    await screen.findByRole('note', { name: 'Incidente de integridade da execução 5b88e483' }),
  ).toHaveTextContent('Integridade da revisão 1 divergente do selo.');
});

it('a decisão divergente do selo aparece marcada e fora da escolha', async () => {
  const decision = (id: string, designation: string): DecisionRecord => ({
    id,
    appraisalId: appraisal.id,
    executionId: SOUND,
    subjectId,
    hash: 'decision-hash',
    document: { subject: { id: subjectId, designation }, value: '6800.00', unit: 'R$/m²' },
    createdAt: '2026-12-11T00:00:00Z',
  });
  open('Laudo', {
    decisions: { [appraisal.id]: [decision(DIVERGENT, 'Adulterado'), decision(SOUND, 'Íntegro')] },
    integrityIncidents: [DIVERGENT],
  });

  const incident = await screen.findByRole('note', {
    name: 'Incidente de integridade da decisão 5b88e483',
  });
  expect(incident).toHaveTextContent(
    'Integridade de decisão profissional divergente do selo registrado.',
  );
  expect(within(incident).queryByRole('button')).toBeNull();
  expect(screen.queryByText(/Adulterado/)).toBeNull();
  const values = within(screen.getByRole('combobox', { name: 'Decisão registrada' }))
    .getAllByRole('option')
    .map(option => (option as HTMLOptionElement).value);
  expect(values).toEqual(['', SOUND]);
  // O núcleo não projeta conclusão sobre ato divergente, e a tela diz por quê.
  expect(
    (await screen.findAllByRole('alert')).some(alert =>
      alert.textContent?.includes('Integridade de decisão profissional'),
    ),
  ).toBe(true);
});

it('o enquadramento divergente do selo aparece marcado e sem conteúdo', async () => {
  const review = {
    id: DIVERGENT,
    appraisalId: appraisal.id,
    executionId: SOUND,
    subjectId,
    hash: 'review-hash',
    document: {
      executionId: SOUND,
      subjectId,
      resultHash: 'result-hash',
      snapshotHash: 'snapshot-hash',
      profileHash: 'profile-hash',
      actorId: 'local',
      recordedAt: '2026-12-11T00:00:00Z',
      professionalName: 'Nome Adulterado',
      professionalRegistration: 'CREA',
      framing: { final_grade: 'III', candidate_grade: null, points: 0, is_final: true },
    },
  } as FramingReview;
  open('Laudo', {
    framingReviews: { [appraisal.id]: [review] },
    integrityIncidents: [DIVERGENT],
  });

  const incident = await screen.findByRole('note', {
    name: 'Incidente de integridade do enquadramento 5b88e483',
  });
  expect(incident).toHaveTextContent(
    'Integridade de enquadramento profissional divergente do selo registrado.',
  );
  expect(within(incident).queryByRole('button')).toBeNull();
  expect(screen.queryByText(/Nome Adulterado/)).toBeNull();
});

it('o laudo divergente do selo aparece marcado e sem ação', async () => {
  const report = (id: string): ReportRecord => ({
    id,
    appraisalId: appraisal.id,
    decisionId: SOUND,
    executionId: SOUND,
    assemblyHash: 'a'.repeat(64),
    status: 'ready',
    artifact: {
      path: `sha256/${'b'.repeat(64)}.docx`,
      sha256: 'b'.repeat(64),
      mediaType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
      sizeBytes: 4096,
    },
    error: null,
    createdAt: '2026-12-11T00:00:00Z',
    seal: { assemblyVersion: 8, modality: 'full' },
  });
  open('Laudo', {
    reports: { [appraisal.id]: [report(DIVERGENT), report(SOUND)] },
    integrityIncidents: [DIVERGENT],
  });

  const incident = await screen.findByRole('note', {
    name: 'Incidente de integridade do laudo 5b88e483',
  });
  expect(incident).toHaveTextContent(
    'Integridade da montagem do laudo divergente do selo registrado.',
  );
  expect(within(incident).queryByRole('button')).toBeNull();
  // O íntegro continua com as ações; o divergente não as oferece.
  expect(screen.getByText('Laudo 4a77d372')).toBeVisible();
  expect(screen.getAllByRole('button', { name: 'Abrir no sistema' })).toHaveLength(1);
  expect(screen.getAllByRole('button', { name: 'Salvar como' })).toHaveLength(1);
});

it('a fonte divergente do selo não é selecionável na preparação de fatores', async () => {
  const source = (id: string, title: string): FactorSourceRecord => ({
    id,
    scope: 'organization',
    appraisalId: null,
    createdAt: '2026-12-11T00:00:00Z',
    versions: [
      {
        sourceId: id,
        version: 1,
        scope: 'organization',
        appraisalId: null,
        document: {
          title,
          origin: 'technical_entity',
          authorEntity: 'Entidade DEMO',
          methodology: 'M',
          sampling: 'S',
          calculations: 'C',
          composition: 'additive_with_separate_offer',
          applicationField: {
            characteristics: [{ key: 'area', minimum: 0.5, maximum: 2, inputField: null }],
            typologies: ['DEMO'],
            regions: ['DEMO'],
            validFrom: '2022-01-01',
            validUntil: '2028-12-31',
          },
          ascertainedAt: '2022-01-01',
          reviewedAt: '2024-01-01',
          conditions: 'Cond',
          limitations: 'Lim',
          evidenceRefs: [],
        },
        evidenceSnapshots: [],
        actorId: 'local',
        recordedAt: '2026-12-11T00:00:00Z',
        hash: 'a'.repeat(64),
        application: { state: 'documented', reasons: [] },
        scientificQualification: { status: 'not_established', reasons: [] },
      },
    ],
    withdrawals: [],
  });
  open('Modelos', {
    factorSources: [source(DIVERGENT, 'Fonte adulterada'), source(SOUND, 'Fonte íntegra')],
    integrityIncidents: [DIVERGENT],
  });

  await screen.findByRole('note', {
    name: 'Incidente de integridade da fonte 5b88e483, versão 1',
  });
  expect(screen.queryByText(/Fonte adulterada/)).toBeNull();
  fireEvent.click(
    screen.getByRole('button', { name: 'Preparar fatores sobre a amostra auditada' }),
  );
  fireEvent.click((await screen.findAllByRole('button', { name: 'Adicionar fator' }))[0]!);
  const choice = await screen.findByRole('combobox', { name: 'Fonte' });
  const values = within(choice)
    .getAllByRole('option')
    .map(option => (option as HTMLOptionElement).value);
  expect(values).toEqual([SOUND]);
});
