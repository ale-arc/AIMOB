import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it } from '#test';
import type { RuntimeAppraisal, RuntimeExecution } from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';

// O Laudo só lê o estado de conclusão: oferece o que o núcleo declara adotável e mostra a
// razão de recusa que o núcleo dá, sem regra própria de adotabilidade ou de julgamento.
it('o Laudo oferece e bloqueia a adoção conforme o estado de conclusão do núcleo', async () => {
  const doc = newDocument(true);
  const subjectId = doc.subjects[0]!.id;
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'current-hash',
    updatedAt: '2026-11-21T00:00:00Z',
    document: doc,
  };
  const execution = (id: string, method: 'regression' | 'factors'): RuntimeExecution =>
    ({
      id,
      appraisalId: appraisal.id,
      revision: 1,
      method,
      status: 'completed',
      inputHash: 'input-hash',
      snapshotHash: 'snapshot-hash',
      resultHash: 'result-hash',
      error: null,
      createdAt: '2026-11-21T00:00:00Z',
      result: null,
    }) as RuntimeExecution;
  const regression = execution('4a77d372-31db-4129-8761-0dcb4a8419ff', 'regression');
  const preparation = execution('5b88e483-42ec-4a3a-9872-1edc5b9520aa', 'factors');
  const pending = 'Adoção sobre regressão corrente exige julgamento profissional aceito do enquadramento.';

  const client = createMemoryClient({
    appraisals: [appraisal],
    executions: { [appraisal.id]: [regression, preparation] },
    overrides: {
      conclusionState: async () => ({
        executions: [
          {
            executionId: regression.id,
            method: 'regression',
            revision: 1,
            subjects: [
              { subjectId, refusal: null, withoutReviewRefusal: pending, reviews: [], decisionIds: [] },
            ],
          },
          {
            executionId: preparation.id,
            method: 'factors',
            revision: 1,
            subjects: [
              {
                subjectId,
                refusal: 'Preparação de fatores não produz estimativa adotável.',
                withoutReviewRefusal: null,
                reviews: [],
                decisionIds: [],
              },
            ],
          },
        ],
      }),
    },
  });

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
  await waitFor(() =>
    expect(screen.getByRole('option', { name: /Regressão · revisão 1/ })).toBeInTheDocument(),
  );
  // A preparação de fatores não é oferecida: o núcleo a recusa para este avaliando.
  expect(screen.queryByRole('option', { name: /Fatores · revisão 1/ })).toBeNull();
  // Sem julgamento, a regressão corrente é recusada com a razão do núcleo.
  expect(await screen.findByText(pending)).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Registrar decisão' }).hasAttribute('disabled')).toBe(true);
});
