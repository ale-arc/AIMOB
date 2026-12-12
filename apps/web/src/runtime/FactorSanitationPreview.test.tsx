import { fireEvent, render, screen, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Schema } from 'effect';
import {
  factorSanitationPreviewResultSchema,
  type RuntimeAppraisal,
  type RuntimeExecution,
} from '@aimob/contracts';
import { expect, it } from '#test';
import { createMemoryClient } from '../client';
import wire from './fixtures/factor-sanitation-preview-fa.json';
import { newDocument } from './document';
import { FactorSanitationPreviewEvidence } from './FactorSanitationPreview';
import { Workbench } from './Workbench';

const decode = Schema.decodeUnknownSync(factorSanitationPreviewResultSchema);

it('transcreve a trajetória simulada sem oferecer exclusão, atos ou adoção', () => {
  const result = decode(wire);
  render(<FactorSanitationPreviewEvidence result={result} />);
  const rounds = screen.getByRole('table', { name: 'Rodadas da prévia de Chauvenet' });
  const first = within(rounds).getAllByRole('row')[1]!;
  expect(first).toHaveTextContent(result.preview.rounds[0]!.candidate!.elementId);
  expect(first).toHaveTextContent('Retirada apenas simulada');
  expect(
    within(rounds)
      .getAllByRole('rowheader')
      .map(header => header.textContent),
  ).toEqual(result.preview.rounds.map(round => String(round.index)));
  expect(screen.getByText(/não confirma exclusões ou reintroduções/)).toBeVisible();
  expect(screen.getByText(/Conjunto final apenas simulado/)).toHaveTextContent(
    result.preview.finalIds.join(', '),
  );
  expect(screen.getByRole('heading', { name: 'Homogeneização e análise de efeito' })).toBeVisible();
  expect(screen.queryByRole('button', { name: /Excluir|Confirmar|Adotar/ })).toBeNull();
});

it('rodada não examinada mostra o motivo sem inventar contagem', () => {
  const unexamined = structuredClone(wire);
  Object.assign(unexamined.preview.rounds.at(-1)!, {
    decision: 'not_examined',
    expectedCount: { state: 'not_examined', value: null, reason: 'Piso operacional atingido.' },
  });
  render(<FactorSanitationPreviewEvidence result={decode(unexamined)} />);
  const rounds = screen.getByRole('table', { name: 'Rodadas da prévia de Chauvenet' });
  const row = within(rounds).getAllByRole('row').at(-1)!;
  expect(within(row).getByRole('cell', { name: 'Não examinado: Piso operacional atingido.' })).toBeVisible();
  expect(row).toHaveTextContent('Critério atendido nesta prévia');
});

it('identidade e estados encadeados da prévia saem em tabelas, sem JSON cru', () => {
  const result = decode(wire);
  const { container } = render(<FactorSanitationPreviewEvidence result={result} />);
  expect(container.querySelector('.runtime-json')).toBeNull();
  const identity = screen.getByRole('table', { name: 'Identidade da prévia' });
  const value = (label: string) =>
    within(identity).getByRole('rowheader', { name: label }).nextElementSibling;
  expect(value('Contrato da prévia')).toHaveTextContent(
    `1.0.0 · ${result.sanitation_preview_contract.sha256}`,
  );
  expect(value('Critério')).toHaveTextContent(
    `chauvenet-candidate · versão 1.0.0 · ${result.criterion_ref.criterionHash}`,
  );
  expect(value('Contrato de fontes')).toHaveTextContent(result.sources_contract.sha256);
  expect(value('Motor')).toHaveTextContent('3.0.0');
  expect(value('Entrada')).toHaveTextContent(result.input_hash);
  expect(value('Avaliando')).toHaveTextContent(result.subject_property_id);
  expect(value('Classificação')).toHaveTextContent('Prévia de saneamento');
  expect(value('Elegibilidade')).toHaveTextContent(
    'Prévia: não · Atos: não · Precisão: não · Adoção: não',
  );
  expect(value('Estado inicial')).toHaveTextContent(result.preview.initialStateHash);
  expect(value('Estado final')).toHaveTextContent(result.preview.finalStateHash);
  expect(value('Preparação congelada')).toHaveTextContent(
    'Idêntica à da homogeneização abaixo',
  );

  const states = screen.getByRole('table', { name: 'Estados encadeados das rodadas' });
  for (const header of ['Rodada', 'Estado de entrada', 'Estado de saída'])
    expect(within(states).getByRole('columnheader', { name: header })).toBeInTheDocument();
  const first = within(states).getAllByRole('row')[1]!;
  expect(first).toHaveTextContent(result.preview.rounds[0]!.inputStateHash);
  expect(first).toHaveTextContent(result.preview.rounds[0]!.outputStateHash);

  for (const header of container.querySelectorAll('th'))
    expect(header.getAttribute('scope'), header.textContent ?? '').toMatch(/^(col|row)$/);
});

it('preparação própria divergente da homogeneização é mostrada por inteiro', () => {
  const divergent = structuredClone(wire);
  divergent.preparation.referenceDate = '2026-10-07';
  render(<FactorSanitationPreviewEvidence result={decode(divergent)} />);
  const identity = screen.getByRole('table', { name: 'Identidade da prévia' });
  expect(
    within(identity).getByRole('rowheader', { name: 'Preparação congelada' }).nextElementSibling,
  ).toHaveTextContent('Própria desta prévia, abaixo');
  expect(screen.getAllByRole('table', { name: 'Preparação congelada' })).toHaveLength(2);
});

it('na bancada, pelo cliente em memória, a execução da prévia mostra as tabelas e nenhum JSON', async () => {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'hash-revisao-1',
    updatedAt: '2026-12-10T00:00:00Z',
    document: newDocument(true),
  };
  const execution: RuntimeExecution = {
    id: '62345678-1234-4234-8234-123456789abc',
    appraisalId: appraisal.id,
    revision: 1,
    method: 'factors',
    status: 'completed',
    inputHash: wire.input_hash,
    snapshotHash: 'c'.repeat(64),
    resultHash: 'd'.repeat(64),
    error: null,
    createdAt: '2026-12-10T00:00:00Z',
    result: decode(wire),
  };
  const client = createMemoryClient({
    appraisals: [appraisal],
    executions: { [appraisal.id]: [execution] },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Resultado' }));
  await screen.findByRole('option', { name: /revisão 1/ });
  fireEvent.change(screen.getByLabelText('Execução'), { target: { value: execution.id } });
  const preview = (
    await screen.findByRole('heading', { name: 'Prévia de Chauvenet' })
  ).closest('section')!;
  const homogenization = screen
    .getByRole('heading', { name: 'Homogeneização e análise de efeito' })
    .closest('section')!;
  for (const section of [preview, homogenization])
    expect(section.querySelector('.runtime-json')).toBeNull();
  const rounds = within(preview).getByRole('table', { name: 'Rodadas da prévia de Chauvenet' });
  expect(within(rounds).getByRole('columnheader', { name: 'z crítico' })).toBeInTheDocument();
  expect(within(rounds).getAllByRole('row')[1]).toHaveTextContent('Retirada apenas simulada');
  expect(within(preview).getByRole('table', { name: 'Identidade da prévia' })).toBeInTheDocument();
  const memory = within(homogenization).getByRole('table', {
    name: 'Memória por comparável (BRL/m2)',
  });
  expect(within(memory).getByRole('columnheader', { name: 'Preço homogeneizado' })).toBeInTheDocument();
  expect(
    within(homogenization).getByRole('table', { name: 'Elementos congelados na preparação' }),
  ).toBeInTheDocument();
});
