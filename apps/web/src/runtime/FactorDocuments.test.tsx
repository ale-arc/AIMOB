import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  factorAdoptionDomainSchema,
  factorDocumentReadinessSchema,
  factorDocumentSchema,
  factorMeanIntervalResultSchema,
  type FactorDocument,
  type RuntimeExecution,
} from '@aimob/contracts';
import { expect, it } from '#test';
import { createMemoryClient } from '../client';
import type { AimobClient } from '../client/types';
import wire from './fixtures/factor-document-fa.json';
import resultWire from './fixtures/factor-mean-interval-fa.json';
import { FactorDocuments } from './FactorDocuments';

const document = Schema.decodeUnknownSync(factorDocumentSchema)(wire.document);
const readiness = Schema.decodeUnknownSync(factorDocumentReadinessSchema)(wire.readiness);
const adoption = Schema.decodeUnknownSync(factorAdoptionDomainSchema)(wire.adoption);
const result = Schema.decodeUnknownSync(factorMeanIntervalResultSchema)(resultWire);
const execution = {
  id: document.executionId,
  appraisalId: document.appraisalId,
  method: 'factors',
  status: 'completed',
  result,
} as unknown as RuntimeExecution;

function mount(overrides: Partial<AimobClient>) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <FactorDocuments client={createMemoryClient({ overrides })} execution={execution} result={result} />
    </QueryClientProvider>,
  );
}

it('gera a memória com chave nova, lista a da execução e mostra a prontidão', async () => {
  const stored: FactorDocument[] = [];
  const keys: string[] = [];
  mount({
    listFactorDocuments: async () => stored.map(record => ({ kind: 'verified' as const, record })),
    generateFactorDocument: async (executionId, subjectId, key) => {
      expect([executionId, subjectId]).toEqual([document.executionId, document.subjectId]);
      keys.push(key);
      stored.push(document, { ...document, id: crypto.randomUUID(), executionId: crypto.randomUUID() });
      return document;
    },
    factorDocumentReadiness: async () => readiness,
  });
  fireEvent.click(screen.getByRole('button', { name: 'Gerar memória de evidências (DOCX)' }));
  const list = await screen.findByRole('list', { name: 'Memórias desta execução' });
  expect(within(list).getAllByRole('button', { name: 'Exportar DOCX' })).toHaveLength(1);
  expect(keys).toHaveLength(1);
  fireEvent.click(within(list).getByRole('button', { name: 'Consultar prontidão' }));
  const checks = await screen.findByRole('list', { name: 'Prontidão da memória' });
  expect(within(checks).getByText(/Atendido: IC80, fatores, fontes e trajetória qualificados/)).toBeVisible();
  expect(within(checks).queryByText(/Assinaturas|Revisão independente/)).toBeNull();
});

it('a memória divergente do selo aparece marcada, sem ação, ao lado da íntegra', async () => {
  const divergent = '5b88e483-42ec-4a3a-9872-1edc5b9520aa';
  const reason = 'Montagem da memória de fatores diverge do selo registrado.';
  mount({
    listFactorDocuments: async () => [
      { kind: 'integrityIncident', id: divergent, reason },
      { kind: 'verified', record: document },
    ],
  });
  const incident = await screen.findByRole('note', {
    name: 'Incidente de integridade da memória 5b88e483',
  });
  expect(incident).toHaveTextContent(reason);
  expect(within(incident).queryByRole('button')).toBeNull();
  const list = screen.getByRole('list', { name: 'Memórias desta execução' });
  expect(within(list).getAllByRole('button', { name: 'Exportar DOCX' })).toHaveLength(1);
});

it('o domínio de adoção central qualificado mostra C e I, B e I∩B separados', async () => {
  let asked: unknown;
  mount({
    listFactorDocuments: async () => [],
    factorAdoptionDomain: async (_appraisalId, intent) => {
      asked = intent;
      return adoption;
    },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Consultar domínio de adoção central' }));
  expect(await screen.findByText(/Adoção central elegível: valor de mercado igual a C/)).toBeVisible();
  expect(asked).toMatchObject({ objective: 'market_value', kind: 'central' });
  const evaluation = screen.getByRole('list', { name: 'Avaliação intervalar' });
  expect(within(evaluation).getByText(/IC80 da média \(I\)/)).toBeVisible();
  expect(within(evaluation).getByText(/Campo de arbítrio \(B\)/)).toBeVisible();
  expect(within(evaluation).getByText(/I∩B, sem cobertura de 80% herdada/)).toBeVisible();
  expect(screen.getByText(adoption.reasons[0]!)).toBeVisible();
});

it('limites ausentes mostram o motivo publicado pelo motor, e só os ausentes', async () => {
  const reason = 'Preços constantes/s0; IC elegível não estabelecido, sem intervalo zero fabricado.';
  const absent = { state: 'unavailable', lower: null, upper: null, reason };
  const blocked = Schema.decodeUnknownSync(factorAdoptionDomainSchema)({
    ...wire.adoption,
    regime: 'factor-central-evidence-only',
    state: 'blocked',
    eligible: false,
    adoptedValue: null,
    evaluationInterval: null,
    evidence: {
      ...wire.adoption.evidence,
      candidateInterval: { ...wire.adoption.evidence.candidateInterval, ...absent },
      intersection: { ...wire.adoption.evidence.intersection, ...absent },
    },
  });
  mount({ listFactorDocuments: async () => [], factorAdoptionDomain: async () => blocked });
  fireEvent.click(screen.getByRole('button', { name: 'Consultar domínio de adoção central' }));
  const list = await screen.findByRole('list', { name: 'Limites ausentes' });
  expect(within(list).getAllByRole('listitem')).toHaveLength(2);
  expect(within(list).getByText(/IC80 da média \(I\)/)).toHaveTextContent(`Indisponível: ${reason}`);
  expect(within(list).getByText(/I∩B/)).toHaveTextContent(`Indisponível: ${reason}`);
});

it('o domínio de adoção fora do escopo fica bloqueado com motivos', async () => {
  const blocked = {
    ...adoption,
    version: '1.1.0' as const,
    regime: 'factor-central-evidence-only' as const,
    state: 'blocked' as const,
    eligible: false,
    adoptedValue: null,
    evaluationInterval: null,
    reasons: ['Prévia obsoleta.'],
  };
  mount({ listFactorDocuments: async () => [], factorAdoptionDomain: async () => blocked });
  fireEvent.click(screen.getByRole('button', { name: 'Consultar domínio de adoção central' }));
  expect(await screen.findByText(/Adoção central bloqueada/)).toBeVisible();
  expect(screen.queryByRole('list', { name: 'Avaliação intervalar' })).toBeNull();
  expect(screen.queryByRole('list', { name: 'Limites ausentes' })).toBeNull();
  expect(screen.getByText('Prévia obsoleta.')).toBeVisible();
});
