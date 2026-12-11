import { render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { factorMeanIntervalResultSchema } from '@aimob/contracts';
import { expect, it } from '#test';
import wire from './fixtures/factor-mean-interval-fa.json';
import { FactorMeanIntervalEvidence } from './FactorMeanInterval';

const decode = Schema.decodeUnknownSync(factorMeanIntervalResultSchema);

it('transcreve os componentes do IC80 sem oferecer precisão ou adoção', () => {
  const result = decode(wire);
  render(<FactorMeanIntervalEvidence result={result} />);
  const table = screen.getByRole('table', { name: 'Componentes do IC80 candidato' });
  const row = (name: string) => within(table).getByRole('row', { name: new RegExp(name) });
  expect(row('Elementos ativos n')).toHaveTextContent(String(result.meanInterval.count));
  expect(row('IC80 candidato I')).toHaveTextContent(/^IC80 candidato I\[/);
  expect(screen.getByText(/Precisão não qualificada/)).toBeVisible();
  expect(screen.getByText(/Adoção pontual e intervalar bloqueadas/)).toBeVisible();
  expect(screen.queryByRole('button')).toBeNull();
});

it('componente indisponível mostra o motivo sem limites imputados', () => {
  const degenerate = structuredClone(wire);
  Object.assign(degenerate.meanInterval.candidateInterval, {
    state: 'unavailable',
    lower: null,
    upper: null,
    reason: 'Preços constantes; IC não estabelecido.',
  });
  render(<FactorMeanIntervalEvidence result={decode(degenerate)} />);
  const table = screen.getByRole('table', { name: 'Componentes do IC80 candidato' });
  expect(
    within(table).getByRole('cell', { name: 'Indisponível: Preços constantes; IC não estabelecido.' }),
  ).toBeVisible();
});
