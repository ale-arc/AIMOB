import { render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { factorSanitationPreviewResultSchema } from '@aimob/contracts';
import { expect, it } from '#test';
import wire from './fixtures/factor-sanitation-preview-fa.json';
import { FactorSanitationPreviewEvidence } from './FactorSanitationPreview';

const decode = Schema.decodeUnknownSync(factorSanitationPreviewResultSchema);

it('transcreve a trajetória simulada sem oferecer exclusão, atos ou adoção', () => {
  const result = decode(wire);
  render(<FactorSanitationPreviewEvidence result={result} />);
  const rounds = screen.getByRole('table', { name: 'Rodadas da prévia de Chauvenet' });
  const first = within(rounds).getAllByRole('row')[1]!;
  expect(first).toHaveTextContent(result.preview.rounds[0]!.candidate!.elementId);
  expect(first).toHaveTextContent('Retirada apenas simulada');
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
