import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { Schema } from 'effect';
import {
  factorSampleJudgmentOutcomeSchema,
  factorSanitationPreviewResultSchema,
  runtimeExecutionSchema,
  type FactorSampleJudgmentCommand,
  type RuntimeAppraisal,
} from '@aimob/contracts';
import { expect, it, vi } from '#test';
import { createMemoryClient } from '../client';
import previewWire from './fixtures/factor-sanitation-preview-fa.json';
import outcomeWire from './fixtures/factor-sample-judgment-outcome.json';
import { FactorSampleJudgments } from './FactorSampleJudgments';

const result = Schema.decodeUnknownSync(factorSanitationPreviewResultSchema)(previewWire);
const outcome = Schema.decodeUnknownSync(factorSampleJudgmentOutcomeSchema)(outcomeWire);
const declaration = {
  credentialId: outcomeWire.receipt.document.command.professional.credentialId,
  credentialHash: outcomeWire.receipt.document.command.professional.credentialHash,
  professionalName: 'Avaliadora DEMO',
  registration: 'CREA-DEMO 123',
};
const appraisal: RuntimeAppraisal = { ...outcome.appraisal, revision: 2 };
const execution = Schema.decodeUnknownSync(runtimeExecutionSchema)({
  id: '62345678-1234-4234-8234-123456789abc',
  appraisalId: appraisal.id,
  revision: appraisal.revision,
  method: 'factors',
  status: 'completed',
  inputHash: previewWire.input_hash,
  snapshotHash: 'c'.repeat(64),
  resultHash: 'd'.repeat(64),
  error: null,
  createdAt: '2026-12-10T00:00:00Z',
  result: previewWire,
});

function setup() {
  const confirm = vi.fn(async (_: string, command: FactorSampleJudgmentCommand) => {
    void command;
    return outcome;
  });
  const onSaved = vi.fn();
  const client = createMemoryClient({
    overrides: {
      factorProfessionalDeclaration: async () => declaration,
      confirmFactorSampleJudgments: confirm,
      listFactorSampleActs: async () => [...outcome.acts],
    },
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <FactorSampleJudgments
        client={client}
        appraisal={appraisal}
        execution={execution}
        result={result}
        disabled={false}
        onSaved={onSaved}
      />
    </QueryClientProvider>,
  );
  return { confirm, onSaved };
}

it('registra o prefixo consecutivo com motivo individual e a declaração do perfil local', async () => {
  const { confirm, onSaved } = setup();
  const first = result.preview.rounds[0]!.candidate!.elementId;
  await screen.findByText(/Autor dos atos: Avaliadora DEMO/);
  const apply = screen.getByRole('button', { name: 'Registrar exclusões por exame humano' });
  fireEvent.click(screen.getByRole('checkbox', { name: `Excluir ${first} · rodada 1` }));
  expect(apply).toBeDisabled();
  fireEvent.change(screen.getByRole('textbox', { name: `Motivo individual de ${first}` }), {
    target: { value: 'Anúncio duplicado, conferido no arquivo original.' },
  });
  fireEvent.click(apply);
  await waitFor(() => expect(onSaved).toHaveBeenCalledWith(outcome.appraisal));
  const command = confirm.mock.calls[0]![1];
  expect(command.kind).toBe('apply_prefix');
  expect(command.expectedHead).toEqual({ revision: 2, documentHash: appraisal.documentHash });
  expect(command.professional.credentialId).toBe(declaration.credentialId);
  if (command.kind !== 'apply_prefix') throw new Error('comando inesperado');
  expect(command.decisions.map(decision => decision.elementId)).toEqual([first]);
  expect(command.cursor.confirmedPrefixCount).toBe(0);
  expect(screen.getByLabelText('Último recibo')).toHaveTextContent('Trajetória aberta');
});

it('lista os atos selados e só oferece reinclusão de observação excluída', async () => {
  setup();
  const table = await screen.findByRole('table', { name: 'Atos individuais registrados' });
  const act = outcome.acts[0]!.document;
  expect(
    await within(table).findByRole('rowheader', { name: `${act.elementId} · Excluído` }),
  ).toBeVisible();
  expect(within(table).getByText(act.justification)).toBeVisible();
  const select = screen.getByRole('combobox', { name: 'Elemento para reinclusão' });
  const excluded = appraisal.document.sample.filter(item => item.excluded).map(item => item.id);
  expect(within(select).getAllByRole('option').slice(1).map(option => option.textContent)).toEqual(
    excluded,
  );
  expect(screen.getByRole('button', { name: 'Registrar reinclusão com motivo novo' })).toBeDisabled();
});
