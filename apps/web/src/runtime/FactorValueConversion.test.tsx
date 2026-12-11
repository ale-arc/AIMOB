import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  factorMeanIntervalResultSchema,
  factorValueConversionSchema,
  type RuntimeExecution,
} from '@aimob/contracts';
import { expect, it } from '#test';
import { createMemoryClient } from '../client';
import conversionWire from './fixtures/factor-value-conversion-fa.json';
import resultWire from './fixtures/factor-mean-interval-fa.json';
import { FactorValueConversion, FactorValueConversionRead } from './FactorValueConversion';

const conversion = Schema.decodeUnknownSync(factorValueConversionSchema)(conversionWire);
const result = Schema.decodeUnknownSync(factorMeanIntervalResultSchema)(resultWire);
const execution = {
  id: conversion.source.executionId,
  appraisalId: conversion.source.appraisalId,
  revision: conversion.source.revision,
  method: 'factors',
  status: 'completed',
  inputHash: conversion.source.inputHash,
  snapshotHash: conversion.source.snapshotHash,
  resultHash: conversion.source.resultHash,
  engineVersion: '4.0.0',
  result,
  error: null,
  createdAt: '2026-12-10T00:00:00Z',
  completedAt: '2026-12-10T00:00:00Z',
} as unknown as RuntimeExecution;

it('mostra original e convertido lado a lado, sem cobertura nem adoção', () => {
  render(<FactorValueConversion conversion={conversion} />);
  const table = screen.getByRole('table', { name: 'Componentes originais e convertidos' });
  expect(within(table).getByRole('columnheader', { name: 'Original (BRL/m2)' })).toBeVisible();
  expect(within(table).getByRole('columnheader', { name: 'Convertido (BRL)' })).toBeVisible();
  expect(within(table).getAllByRole('row')).toHaveLength(6);
  expect(screen.getByText(/Multiplicação pela base/)).toBeVisible();
  expect(screen.getByText(/não herda cobertura nem precisão/)).toBeVisible();
  expect(screen.queryByRole('button')).toBeNull();
});

it('consulta só quando pedido e recusa conversão de outra origem', async () => {
  let calls = 0;
  const client = createMemoryClient({
    overrides: {
      factorValueConversion: async () => {
        calls += 1;
        return calls === 1
          ? conversion
          : { ...conversion, source: { ...conversion.source, inputHash: '0'.repeat(64) } };
      },
    },
  });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <FactorValueConversionRead client={client} execution={execution} result={result} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  const button = screen.getByRole('button', { name: 'Consultar conversão de magnitude' });
  fireEvent.click(button);
  expect(
    await screen.findByRole('region', { name: 'Conversão na referência congelada' }),
  ).toBeVisible();
  fireEvent.click(button);
  expect(await screen.findByRole('alert')).toHaveTextContent('diverge da execução congelada');
});
