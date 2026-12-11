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

it('gera a memória com chave nova, lista a da execução e mostra a prontidão bloqueada', async () => {
  const stored: FactorDocument[] = [];
  const keys: string[] = [];
  mount({
    listFactorDocuments: async () => [...stored],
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
  expect(within(checks).getByText(/Pendente: Assinaturas desta versão/)).toBeVisible();
});

it('o domínio de adoção é consultado como central e fica bloqueado com motivos', async () => {
  let asked: unknown;
  mount({
    listFactorDocuments: async () => [],
    factorAdoptionDomain: async (_appraisalId, intent) => {
      asked = intent;
      return adoption;
    },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Consultar domínio de adoção central' }));
  expect(await screen.findByText(/Adoção central bloqueada/)).toBeVisible();
  expect(asked).toMatchObject({ objective: 'market_value', kind: 'central' });
  expect(screen.getByText(adoption.reasons[0]!)).toBeVisible();
});
