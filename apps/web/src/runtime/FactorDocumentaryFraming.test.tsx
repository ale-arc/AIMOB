import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  factorDocumentaryFramingSchema,
  factorMeanIntervalResultSchema,
  type RuntimeExecution,
} from '@aimob/contracts';
import { expect, it } from '#test';
import { createMemoryClient } from '../client';
import framingWire from './fixtures/factor-documentary-framing-fa.json';
import resultWire from './fixtures/factor-mean-interval-fa.json';
import { FactorDocumentaryFraming, FactorDocumentaryFramingRead } from './FactorDocumentaryFraming';

const framing = Schema.decodeUnknownSync(factorDocumentaryFramingSchema)(framingWire);
const result = Schema.decodeUnknownSync(factorMeanIntervalResultSchema)(resultWire);
const execution = {
  id: framing.source.executionId,
  appraisalId: framing.source.appraisalId,
  revision: framing.source.revision,
  method: 'factors',
  status: 'completed',
  inputHash: framing.source.inputHash,
  snapshotHash: framing.source.snapshotHash,
  resultHash: framing.source.resultHash,
  engineVersion: '4.0.0',
  result,
  error: null,
  createdAt: '2026-12-10T00:00:00Z',
  completedAt: '2026-12-10T00:00:00Z',
} as unknown as RuntimeExecution;

function renderRead(client: ReturnType<typeof createMemoryClient>) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <FactorDocumentaryFramingRead client={client} execution={execution} result={result} />
    </QueryClientProvider>,
  );
}

it('mostra os itens profissionais pendentes e o teto apenas como hipótese', () => {
  render(<FactorDocumentaryFraming framing={framing} />);
  const table = screen.getByRole('table', { name: /Tabela 3/ });
  expect(within(table).getByRole('row', { name: /Caracterização do avaliando/ })).toHaveTextContent(
    'Pendente',
  );
  expect(
    within(table).getByRole('row', { name: /Quantidade efetiva de dados/ }),
  ).toHaveTextContent('Componente limitado calculado');
  expect(screen.getByText(/Total e grau de fundamentação efetivos ausentes/)).toBeVisible();
  expect(screen.getByRole('complementary', { name: 'Hipótese documental favorável' })).toBeVisible();
});

it('consulta o plano só quando pedido e recusa origem de outra execução', async () => {
  let calls = 0;
  const forged = structuredClone(framing);
  const client = createMemoryClient({
    overrides: {
      factorDocumentaryFraming: async () => {
        calls += 1;
        return calls === 1 ? framing : { ...forged, source: { ...forged.source, revision: 99 } };
      },
    },
  });
  renderRead(client);
  expect(calls).toBe(0);
  const button = screen.getByRole('button', { name: 'Consultar plano documental de fatores' });
  fireEvent.click(button);
  expect(await screen.findByRole('region', { name: 'Plano documental de fatores' })).toBeVisible();
  fireEvent.click(button);
  expect(await screen.findByRole('alert')).toHaveTextContent('diverge da execução congelada');
  expect(screen.queryByRole('region', { name: 'Plano documental de fatores' })).toBeNull();
});
