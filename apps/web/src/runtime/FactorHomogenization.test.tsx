import { render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { factorHomogenizationResultSchema } from '@aimob/contracts';
import { expect, it } from '#test';
import wire from './fixtures/factor-homogenization-fa.json';
import historicalZero from '../../../../crates/aimob-core/tests/fixtures/factor-historical-excluded-zero.json';
import { FactorHomogenizationEvidence } from './FactorHomogenization';

const decode = Schema.decodeUnknownSync(factorHomogenizationResultSchema);

it('transcreve F-A com oferta separada de parcelas e M, no mesmo conjunto, sem adoção', () => {
  const result = decode(wire);
  render(<FactorHomogenizationEvidence result={result} />);
  expect(screen.queryByRole('alert')).toBeNull();
  const memory = screen.getByRole('table', { name: 'Memória por comparável (BRL/m2)' });
  const row = within(memory).getByRole('row', { name: /FA-A.*100/ });
  expect(within(row).getByRole('cell', { name: '100' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '90' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '1,1' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '99' })).toBeVisible();
  expect(row).toHaveTextContent('0,2');
  expect(row).toHaveTextContent(result.homogenization.elements[0]!.factors[0]!.sourceRef.hash);
  const comparison = screen.getByRole('table', {
    name: 'Efeito no mesmo conjunto e na mesma base',
  });
  const homogenized = within(comparison).getByRole('row', { name: /Oferta e fatores/ });
  expect(homogenized).toHaveTextContent('111');
  expect(homogenized).toHaveTextContent('189');
  expect(screen.getByText(/Precisão e adoção permanecem indisponíveis/)).toBeVisible();
  expect(screen.getByText(/^ABNT NBR 14653-2:2011 · 2011\.v5 · 9b5744/)).toBeVisible();
  expect(screen.queryByRole('button', { name: /Excluir|Sanear|Adotar/ })).toBeNull();
});

it('identifica a limitação histórica 2.1.0 sem substituir a dispersão publicada', () => {
  render(<FactorHomogenizationEvidence result={decode(historicalZero)} />);
  expect(screen.getByRole('alert')).toHaveTextContent('Resultado histórico 2.1.0');
  const audit = screen.getByRole('table', { name: 'Estado auditado das exclusões' });
  const row = within(audit).getByRole('row', { name: /Originais de todos os registros/ });
  expect(row).toHaveTextContent('FA-A, FA-B, FA-C');
  expect(row).toHaveTextContent('Calculada');
});

it('indisponibilidade mantém o conjunto e as razões sem preço homogeneizado fictício', () => {
  const unavailable = {
    ...wire,
    homogenization: {
      state: 'unavailable',
      reasons: ['Fonte documental pendente: matemática não disponível.'],
      elements: [],
    },
    analysis: {
      ...wire.analysis,
      isolated: [],
      homogenized: {
        ...wire.analysis.homogenized,
        state: 'unavailable',
        reasons: ['Mesmo conjunto não examinável para homogeneização.'],
        mean: null,
        sampleVariance: null,
        sampleStandardDeviation: null,
        coefficientOfVariationPercent: null,
      },
    },
  };
  render(<FactorHomogenizationEvidence result={decode(unavailable)} />);
  expect(screen.getByText('Homogeneização indisponível.')).toBeVisible();
  expect(screen.getByText('Fonte documental pendente: matemática não disponível.')).toBeVisible();
  expect(screen.getByText(/Mesmos comparáveis: FA-A, FA-B, FA-C/)).toBeVisible();
  expect(screen.queryByRole('table', { name: 'Memória por comparável (BRL/m2)' })).toBeNull();
  const row = within(
    screen.getByRole('table', { name: 'Efeito no mesmo conjunto e na mesma base' }),
  ).getByRole('row', { name: /Oferta e fatores/ });
  expect(row).toHaveTextContent('Mesmo conjunto não examinável para homogeneização.');
  expect(within(row).queryByRole('cell', { name: '0' })).toBeNull();
});
