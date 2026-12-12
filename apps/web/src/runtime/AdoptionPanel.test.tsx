import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it, vi } from '#test';
import type { RuntimeAppraisal, RuntimeExecution } from '@aimob/contracts';
import { createMemoryClient, type AdoptionBasis, type AimobClient } from '../client';
import { useAdoption } from './adoption';
import { AdoptionPanel } from './AdoptionPanel';
import { newDocument } from './document';
import { RECOVERY_DEBOUNCE_MS, recoveryDraft, webRecoveryStore } from './recovery';
import { unwrittenReason } from './workbench/revision-reason';
import { Workbench } from './Workbench';

const APPRAISAL = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const EXECUTION = '4a77d372-31db-4129-8761-0dcb4a8419ff';
const FIRST = '2f0f7d4e-3c1a-4f4a-9d55-0d6f1d3e9a10';
const SECOND = '7b1f3c2a-9d4e-4c8b-a6f1-2e3d4c5b6a70';

function regressionBasis(subjectId: string, pointEstimate: string): AdoptionBasis {
  const estimate = Number(pointEstimate);
  const around = (ratio: number) => ({
    low: (estimate * (1 - ratio)).toFixed(8),
    high: (estimate * (1 + ratio)).toFixed(8),
  });
  return {
    executionId: EXECUTION,
    subjectId,
    method: 'regression',
    unit: 'R$/m²',
    pointEstimate,
    confidenceInterval: around(0.05),
    predictionInterval: around(0.2),
    arbitrationInterval: around(0.15),
    admissibleValueInterval: { marketValue: around(0.05), price: around(0.15) },
    maximumDeviationPercent: 15,
    unavailableReasons: {},
  };
}

const factorsBasis: AdoptionBasis = {
  ...regressionBasis(FIRST, '4618.80000000'),
  method: 'factors',
  predictionInterval: null,
  admissibleValueInterval: { marketValue: { low: '4400.00000000', high: '4800.00000000' }, price: null },
  maximumDeviationPercent: null,
  unavailableReasons: {
    prediction_interval:
      'O tratamento por fatores publica só o intervalo da média; não há intervalo de predição individual.',
    price:
      'O tratamento por fatores publica só o intervalo da média; não há intervalo de predição individual.',
  },
};

function setup(
  bases: Record<string, AdoptionBasis>,
  method: RuntimeExecution['method'] = 'regression',
) {
  const document = {
    ...newDocument(true),
    subjects: [
      { id: FIRST, designation: 'Apartamento 101', values: { area: 72 } },
      { id: SECOND, designation: 'Apartamento 202', values: { area: 80 } },
    ],
  };
  const appraisal: RuntimeAppraisal = {
    id: APPRAISAL,
    revision: 1,
    documentHash: 'hash',
    updatedAt: '2026-12-10T00:00:00Z',
    document,
  };
  const execution: RuntimeExecution = {
    id: EXECUTION,
    appraisalId: APPRAISAL,
    revision: 1,
    method,
    status: 'completed',
    inputHash: 'input-hash',
    snapshotHash: 'snapshot-hash',
    resultHash: 'result-hash',
    error: null,
    createdAt: '2026-12-10T00:00:00Z',
    result: null,
  };
  const recordDecision = vi.fn<AimobClient['recordDecision']>(async (appraisalId, input) => ({
    id: '9d3c2b1a-0f9e-4d8c-b7a6-5e4f3d2c1b0a',
    appraisalId,
    hash: 'dec',
    document: { ...input, subject: { designation: 'Apartamento 101' }, unit: 'R$/m²' },
  }));
  const client = createMemoryClient({
    appraisals: [appraisal],
    executions: { [APPRAISAL]: [execution] },
    overrides: {
      adoptionBasis: async (_appraisal, _execution, subjectId) => {
        const basis = bases[subjectId];
        if (!basis) throw new Error('Avaliando sem projeção.');
        return basis;
      },
      recordDecision,
    },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  return { recordDecision };
}

async function openAdoption() {
  fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
  fireEvent.change(await screen.findByLabelText('Resultado para adoção'), {
    target: { value: EXECUTION },
  });
  return screen.findByLabelText('Base para adoção');
}

const valueField = () => screen.getByLabelText('Valor adotado (R$/m²)');

it('mostra estimativa, IC, IP, campo e intervalo admissível e pré-preenche a estimativa exata', async () => {
  const { recordDecision } = setup({ [FIRST]: regressionBasis(FIRST, '6523.41372915') });
  const basis = await openAdoption();
  for (const label of [
    'Estimativa de tendência central',
    'IC — intervalo de confiança da estimativa',
    'IP — intervalo de predição',
    'Campo de arbítrio (±15%)',
    'Intervalo admissível — valor de mercado (IC ∩ campo)',
    'Intervalo admissível — preço (IP ∩ campo)',
  ]) {
    expect(within(basis).getByText(label)).toBeInTheDocument();
  }
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  expect(screen.getByLabelText('Posição do valor adotado')).toHaveTextContent(
    'Igual à estimativa · dentro do campo de arbítrio',
  );
  expect(recordDecision).not.toHaveBeenCalled();

  fireEvent.change(screen.getByLabelText('Justificativa da adoção'), {
    target: { value: 'Adotada a estimativa de tendência central sem arbitramento.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar decisão' }));
  await waitFor(() => expect(recordDecision).toHaveBeenCalledTimes(1));
  const input = recordDecision.mock.calls[0]![1];
  expect(input.value).toBe('6523.41372915');
  expect(input).not.toHaveProperty('arbitrationInsufficiency');
});

it('em fatores, o IP aparece indisponível com o motivo do motor, sem IC no lugar dele', async () => {
  setup({ [FIRST]: factorsBasis }, 'factors');
  const basis = await openAdoption();
  const ip = within(basis).getByText('IP — intervalo de predição').parentElement!;
  expect(ip).toHaveTextContent('Indisponível: O tratamento por fatores publica só o intervalo da média');
  expect(within(basis).getByText('Intervalo admissível — preço (IP ∩ campo)').parentElement!).toHaveTextContent(
    'Indisponível',
  );
});

it('troca de avaliando refaz o pré-preenchimento só se o campo não foi editado', async () => {
  setup({
    [FIRST]: regressionBasis(FIRST, '6523.41372915'),
    [SECOND]: regressionBasis(SECOND, '7100.12345678'),
  });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  const subject = screen.getByLabelText('Avaliando');

  fireEvent.change(subject, { target: { value: SECOND } });
  await waitFor(() => expect(valueField()).toHaveValue('7100,12345678'));
  expect(screen.queryByRole('status')).toBeNull();

  fireEvent.change(valueField(), { target: { value: '7.000' } });
  expect(screen.getByLabelText('Posição do valor adotado')).toHaveTextContent(/Desvio de -1,41%/);
  fireEvent.change(subject, { target: { value: FIRST } });
  await waitFor(() =>
    expect(screen.getByRole('status')).toHaveTextContent('não foi substituído pela estimativa'),
  );
  expect(valueField()).toHaveValue('7.000');

  fireEvent.click(screen.getByRole('button', { name: 'Restaurar estimativa' }));
  expect(valueField()).toHaveValue('6523,41372915');
  expect(screen.queryByRole('status')).toBeNull();
});

it('sem base para o novo avaliando, não deixa a estimativa do anterior no campo', async () => {
  setup({ [FIRST]: regressionBasis(FIRST, '6523.41372915') });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  fireEvent.change(screen.getByLabelText('Avaliando'), { target: { value: SECOND } });
  expect(await screen.findByText('Avaliando sem projeção.')).toBeInTheDocument();
  expect(valueField()).toHaveValue('');
});

it('navegar entre abas e pré-preencher nunca registra adoção', async () => {
  const { recordDecision } = setup({ [FIRST]: regressionBasis(FIRST, '6523.41372915') });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  fireEvent.click(screen.getByRole('button', { name: 'Caso' }));
  fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  expect(recordDecision).not.toHaveBeenCalled();
});

it('fora do campo de arbítrio pede e envia a insuficiência consignada (8.2.1.5.3)', async () => {
  const { recordDecision } = setup({ [FIRST]: regressionBasis(FIRST, '6000.00000000') });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6000,00000000'));
  fireEvent.change(valueField(), { target: { value: '8.000' } });
  expect(screen.getByLabelText('Posição do valor adotado')).toHaveTextContent('fora do campo de arbítrio');
  fireEvent.change(screen.getByLabelText(/Insuficiência do campo de arbítrio/), {
    target: { value: 'Mercado sem paradigma para o padrão construtivo do avaliando.' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa da adoção'), {
    target: { value: 'Valor arbitrado acima do campo pela raridade do imóvel.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar decisão' }));
  await waitFor(() => expect(recordDecision).toHaveBeenCalledTimes(1));
  expect(recordDecision.mock.calls[0]![1]).toMatchObject({
    value: '8000',
    arbitrationInsufficiency: {
      justification: 'Mercado sem paradigma para o padrão construtivo do avaliando.',
    },
  });
});

it('valor e insuficiência em redação entram na recuperação e na jornada até a decisão', async () => {
  const store = webRecoveryStore();
  const { recordDecision } = setup({ [FIRST]: regressionBasis(FIRST, '6000.00000000') });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6000,00000000'));
  // Relógio simulado só da edição à gravação: a pausa do rascunho passa sem espera real.
  vi.useFakeTimers();
  fireEvent.change(valueField(), { target: { value: '8.000' } });
  fireEvent.change(screen.getByLabelText(/Insuficiência do campo de arbítrio/), {
    target: { value: 'Mercado sem paradigma para o padrão construtivo.' },
  });
  act(() => {
    vi.advanceTimersByTime(RECOVERY_DEBOUNCE_MS);
  });
  vi.useRealTimers();

  const pending = screen.getByRole('list', { name: 'Pendências da avaliação' });
  expect(pending).toHaveTextContent(
    'Laudo: Valor adotado e justificativa de arbítrio em redação, ainda não registrados.',
  );
  expect(store.list(APPRAISAL)[0]?.panels).toEqual({
    adoption: {
      key: `${EXECUTION}/${FIRST}`,
      text: '8.000',
      insufficiency: 'Mercado sem paradigma para o padrão construtivo.',
    },
  });
  expect(recordDecision).not.toHaveBeenCalled();

  fireEvent.change(screen.getByLabelText('Justificativa da adoção'), {
    target: { value: 'Valor arbitrado acima do campo pela raridade do imóvel.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar decisão' }));
  await waitFor(() => expect(recordDecision).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(store.list(APPRAISAL)).toEqual([]));
  expect(screen.queryByText(/Valor adotado e justificativa de arbítrio em redação/)).toBeNull();
});

it('retomar devolve o valor e a insuficiência ao mesmo par execução e avaliando, sem adotar', async () => {
  const store = webRecoveryStore();
  const document = {
    ...newDocument(true),
    subjects: [
      { id: FIRST, designation: 'Apartamento 101', values: { area: 72 } },
      { id: SECOND, designation: 'Apartamento 202', values: { area: 80 } },
    ],
  };
  store.save(
    recoveryDraft(
      { appraisalId: APPRAISAL, instanceId: 'sessao-anterior', baseRevision: 1, baseHash: 'hash' },
      {
        document,
        revisionReason: unwrittenReason,
        decisionReason: 'Fundamento em redação.',
        panels: {
          adoption: { key: `${EXECUTION}/${FIRST}`, text: '8.000', insufficiency: 'Sem paradigma.' },
        },
      },
      new Date(),
    ),
  );
  const { recordDecision } = setup({ [FIRST]: regressionBasis(FIRST, '6000.00000000') });

  const offers = await screen.findByRole('region', { name: 'Rascunhos recuperáveis' });
  fireEvent.click(within(offers).getByRole('button', { name: 'Retomar rascunho' }));
  // Dentro de waitFor, só booleanos e textos: um matcher de elemento que falha formata o documento
  // inteiro do happy-dom e custa segundos por tentativa.
  await waitFor(() =>
    expect(screen.queryByRole('region', { name: 'Rascunhos recuperáveis' }) === null).toBe(true),
  );
  await openAdoption();

  await waitFor(() => expect((valueField() as HTMLInputElement).value).toBe('8.000'));
  expect(screen.getByLabelText(/Insuficiência do campo de arbítrio/)).toHaveValue('Sem paradigma.');
  expect(screen.getByLabelText('Justificativa da adoção')).toHaveValue('Fundamento em redação.');
  expect(recordDecision).not.toHaveBeenCalled();
});

it('recusa forma ambígua com a mensagem que diz como escrever', async () => {
  setup({ [FIRST]: regressionBasis(FIRST, '6523.41372915') });
  await openAdoption();
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  fireEvent.change(valueField(), { target: { value: '6.5' } });
  expect(screen.getByRole('alert')).toHaveTextContent('Use vírgula para decimais');
});

it('na aba Laudo, cada decisão mostra valor adotado, estimativa, campo de arbítrio e justificativa', async () => {
  const document = newDocument(true);
  const appraisal: RuntimeAppraisal = {
    id: APPRAISAL,
    revision: 1,
    documentHash: 'hash',
    updatedAt: '2026-12-10T00:00:00Z',
    document,
  };
  const client = createMemoryClient({
    appraisals: [appraisal],
    decisions: {
      [APPRAISAL]: [
        {
          id: '9d3c2b1a-0f9e-4d8c-b7a6-5e4f3d2c1b0a',
          executionId: EXECUTION,
          subjectId: FIRST,
          hash: 'dec',
          document: {
            executionId: EXECUTION,
            subjectId: FIRST,
            subject: { designation: 'Apartamento 101' },
            value: '6600',
            unit: 'R$/m²',
            justification: 'Arbitrado pela vista permanente do avaliando.',
          },
        },
      ],
    },
    overrides: { adoptionBasis: async () => regressionBasis(FIRST, '6000.00000000') },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Laudo' }));
  const table = await screen.findByRole('table', { name: 'Decisões e base para adoção' });
  await waitFor(() => expect(table).toHaveTextContent('6.000,00 (+10%)'));
  const row = within(table).getByRole('rowheader', { name: 'Apartamento 101' }).closest('tr')!;
  expect(row).toHaveTextContent('6.600,00 R$/m²');
  expect(row).toHaveTextContent('5.100,00 a 6.900,00');
  expect(row).toHaveTextContent('Arbitrado pela vista permanente do avaliando.');
});

function GradeIIIHarness({ client }: { client: AimobClient }) {
  const adoption = useAdoption({ client, appraisalId: APPRAISAL, executionId: EXECUTION, subjectId: FIRST });
  return <AdoptionPanel adoption={adoption} unit="R$/m²" gradeIII disabled={false} />;
}

it('com Grau III e valor diferente da estimativa, avisa antes do envio e restaura a estimativa', async () => {
  const client = createMemoryClient({
    overrides: { adoptionBasis: async () => regressionBasis(FIRST, '6523.41372915') },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <GradeIIIHarness client={client} />
    </QueryClientProvider>,
  );
  await waitFor(() => expect(valueField()).toHaveValue('6523,41372915'));
  expect(screen.queryByRole('alert')).toBeNull();
  fireEvent.change(valueField(), { target: { value: '6523,41' } });
  expect(screen.getByRole('alert')).toHaveTextContent('Grau III');
  fireEvent.click(screen.getByRole('button', { name: 'Restaurar estimativa' }));
  expect(valueField()).toHaveValue('6523,41372915');
  expect(screen.queryByRole('alert')).toBeNull();
});
