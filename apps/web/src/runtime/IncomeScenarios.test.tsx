import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { Schema } from 'effect';
import {
  incomeScenarioReportSchema,
  incomeScenariosSchema,
  type IncomeScenarios,
  type RuntimeAppraisal,
  type RuntimeDocument,
} from '@aimob/contracts';
import { expect, it } from '#test';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { newIncomeCapitalization } from './income-capitalization';
import { newIncomeDcf } from './income-dcf';
import { newIncomeScenarios } from './income-scenarios';
import { newIncomeSchedule } from './income-schedule';
import { IncomeScenariosEditor, IncomeScenariosRead, IncomeScenariosView } from './IncomeScenarios';
import { newInvolutive } from './involutive-premises';
import { useScenarioReferences } from './useScenarioReferences';
import { Workbench } from './Workbench';

const report = Schema.decodeUnknownSync(incomeScenarioReportSchema)(
  fixtures.responses.incomeScenarios,
);

it('mostra os três cenários, a diferença para o base e as recusas de adoção', () => {
  render(<IncomeScenariosView report={report} />);
  const scenarios = within(screen.getByRole('table', { name: 'Cenários' }));
  expect(scenarios.getAllByRole('row')).toHaveLength(4);
  expect(scenarios.getByRole('row', { name: /^Adverso/ })).toHaveTextContent('397.485');
  const refusals = within(screen.getByRole('list', { name: 'Recusas de adoção dos cenários' }));
  expect(refusals.getByText(/contrato ainda não qualificado/)).toBeVisible();
  expect(screen.getByText(/minuta de evidência/)).toBeVisible();
});

function editor(document: RuntimeDocument) {
  let value: IncomeScenarios | undefined;
  function Editor() {
    return (
      <IncomeScenariosEditor
        value={value}
        document={document}
        references={useScenarioReferences(document)}
        disabled={false}
        onChange={next => (value = next)}
        onRemove={() => (value = undefined)}
      />
    );
  }
  const view = render(<Editor />);
  return { value: () => value, rerender: () => view.rerender(<Editor />) };
}

/** Capitalização com aluguel de 1000 e taxa de 8%; o adverso varia a taxa e a sensibilidade também. */
function confirmedCase(): RuntimeDocument {
  const blank = newIncomeCapitalization('2026-11-21');
  const incomeCapitalization = { ...blank, income: { ...blank.income, grossMonthlyRent: '1000' } };
  const document = {
    ...newDocument(true),
    baseDate: '2026-11-21',
    incomeCapitalization,
  } as RuntimeDocument;
  const scenarios = newIncomeScenarios(document, 'capitalization')!;
  const atRate = (value: string) => ({
    family: 'capitalization' as const,
    capitalization: {
      ...incomeCapitalization,
      capitalizationRate: { ...incomeCapitalization.capitalizationRate, value },
    },
  });
  return {
    ...document,
    incomeScenarios: {
      ...scenarios,
      adverse: { ...scenarios.adverse, premises: atRate('0.10') },
      favorable: { ...scenarios.favorable, premises: atRate('0.06') },
      sensitivities: [
        { id: 'taxa', dimension: 'rate', justification: 'Faixa.', premises: atRate('0.09') },
      ],
    },
  };
}

/** Bancada na etapa Modelos, com o rascunho legível pelo que ela confirmaria. */
function bench(document: RuntimeDocument) {
  const appraisal: RuntimeAppraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document,
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  };
  let written: RuntimeDocument | undefined;
  const client = createMemoryClient({
    appraisals: [appraisal],
    overrides: {
      updateAppraisal: async (_id, _revision, next) => {
        written = next;
        return { ...appraisal, revision: 4, document: next };
      },
    },
  });
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Workbench client={client} appraisal={appraisal} onSaved={() => {}} />
    </QueryClientProvider>,
  );
  const step = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
  step('Modelos');
  return {
    step,
    confirm: async () => {
      step('Confirmar alterações');
      await waitFor(() => expect(written).toBeDefined());
      return written!;
    },
  };
}

/** Muda o aluguel da capitalização do caso, não o de um cenário. */
function setBaseRent(value: string) {
  const family = screen.getAllByRole('group', { name: 'Capitalização da renda' })[0]!;
  fireEvent.change(within(family).getByRole('textbox', { name: 'Aluguel bruto mensal' }), {
    target: { value },
  });
}
const group = (name: string) => within(screen.getByRole('group', { name }));
const outdatedNotice = () => screen.queryByText(/deixou desatualizado/);
const rents = (document: RuntimeDocument) => {
  const { adverse, favorable, sensitivities } = document.incomeScenarios!;
  return [adverse, favorable, ...sensitivities].map(({ premises }) =>
    premises.family === 'capitalization' ? premises.capitalization.income.grossMonthlyRent : '',
  );
};
const rates = (document: RuntimeDocument) => {
  const { adverse, favorable, sensitivities } = document.incomeScenarios!;
  return [adverse, favorable, ...sensitivities].map(({ premises }) =>
    premises.family === 'capitalization' ? premises.capitalization.capitalizationRate.value : '',
  );
};

it('mudar a família marca os cenários e avisa; readotar o base resolve e mantém a variação', async () => {
  const { step, confirm } = bench(confirmedCase());
  expect(outdatedNotice()).toBeNull();

  setBaseRent('1200');
  expect(outdatedNotice()).toHaveTextContent(
    'cenário adverso, cenário favorável, sensibilidade taxa',
  );
  expect(group('Cenário adverso').getByText(/A família de origem mudou/)).toHaveTextContent(
    'aluguel ou preço',
  );
  // A marca sobrevive à troca de etapa.
  step('Caso');
  step('Modelos');
  expect(outdatedNotice()).toBeVisible();

  fireEvent.click(
    screen.getByRole('button', { name: 'Readotar as premissas do base (cenário adverso)' }),
  );
  expect(group('Cenário adverso').queryByText(/A família de origem mudou/)).toBeNull();
  expect(outdatedNotice()).toHaveTextContent('cenário favorável, sensibilidade taxa');
  fireEvent.click(
    screen.getByRole('button', { name: 'Readotar as premissas do base em todos' }),
  );
  expect(outdatedNotice()).toBeNull();

  const written = await confirm();
  expect(rents(written)).toEqual(['1200', '1200', '1200']);
  expect(rates(written)).toEqual(['0.10', '0.06', '0.09']);
});

it('desfazer a readoção devolve as premissas e a marca; editar o cenário encerra o desfazer', () => {
  bench(confirmedCase());
  setBaseRent('1200');
  const readopt = () =>
    fireEvent.click(
      screen.getByRole('button', { name: 'Readotar as premissas do base (cenário adverso)' }),
    );
  const undo = { name: 'Desfazer a readoção (cenário adverso)' };
  readopt();
  fireEvent.click(screen.getByRole('button', undo));
  expect(outdatedNotice()).toHaveTextContent('cenário adverso');

  readopt();
  fireEvent.change(
    group('Cenário adverso').getByRole('textbox', { name: 'Vacância (fração do aluguel bruto)' }),
    { target: { value: '0.1' } },
  );
  expect(screen.queryByRole('button', undo)).toBeNull();
});

it('cenário declarado no rascunho também acompanha a família, mesmo trocando de etapa', () => {
  const { incomeScenarios: _, ...document } = confirmedCase();
  const { step } = bench(document as RuntimeDocument);
  setBaseRent('1100');
  fireEvent.click(screen.getByRole('button', { name: 'Declarar cenários' }));
  expect(outdatedNotice()).toBeNull();
  setBaseRent('1200');
  step('Caso');
  step('Modelos');
  expect(outdatedNotice()).toHaveTextContent('cenário adverso, cenário favorável');
  // O valor próprio não é herança: o cenário fica em dia e só difere do base.
  fireEvent.change(
    group('Cenário adverso').getByRole('textbox', { name: 'Aluguel bruto mensal' }),
    { target: { value: '900' } },
  );
  expect(outdatedNotice()).not.toHaveTextContent('cenário adverso');
});

it('readotar os fluxos atualiza o texto em edição do cenário', () => {
  const incomeSchedule = newIncomeSchedule('2026-11-21');
  const document = {
    ...newDocument(true),
    baseDate: '2026-11-21',
    incomeSchedule,
    incomeDcf: newIncomeDcf('real'),
  } as RuntimeDocument;
  bench({ ...document, incomeScenarios: newIncomeScenarios(document, 'dcf')! });
  const name = 'Fluxos do fim de cada mês, um por linha';
  const flows = Array.from({ length: 12 }, () => '50').join('\n');
  const base = screen.getAllByRole('textbox', { name })[0]!;
  fireEvent.change(base, { target: { value: flows } });
  fireEvent.blur(base);
  fireEvent.click(
    screen.getByRole('button', { name: 'Readotar as premissas do base (cenário adverso)' }),
  );
  expect(group('Cenário adverso').getByRole('textbox', { name })).toHaveValue(flows);
});

it('mostra, ao editar, a diferença para o base nas dimensões variadas', () => {
  bench(confirmedCase());
  const table = () =>
    within(screen.getByRole('table', { name: 'Diferença para o base: cenário adverso' }));
  expect(table().getAllByRole('row')).toHaveLength(2);
  expect(table().getByRole('row', { name: /Taxa de capitalização/ })).toHaveTextContent(
    'TaxaTaxa de capitalização0,080,10+0,02',
  );
  fireEvent.change(
    group('Cenário adverso').getByRole('textbox', { name: 'Aluguel bruto mensal' }),
    { target: { value: '900.50' } },
  );
  expect(table().getByRole('row', { name: /Aluguel bruto mensal/ })).toHaveTextContent(
    'Aluguel ou preçoAluguel bruto mensal1.000900,50-99,5',
  );
  // A fonte não é premissa: não entra na diferença.
  fireEvent.change(
    group('Cenário adverso').getAllByRole('textbox', { name: 'Fonte e justificativa' })[0]!,
    { target: { value: 'Outra fonte.' } },
  );
  expect(table().getAllByRole('row')).toHaveLength(3);
});

it('readotar o base que trocou o período da taxa mantém a própria e mostra os períodos', async () => {
  const monthly = (value: string) => ({ value, period: 'monthly' as const });
  const document = confirmedCase();
  const scenarios = document.incomeScenarios!;
  const atRate = (premises: (typeof scenarios)['adverse']['premises'], value: string) =>
    premises.family === 'capitalization'
      ? {
          ...premises,
          capitalization: {
            ...premises.capitalization,
            capitalizationRate: {
              ...premises.capitalization.capitalizationRate,
              ...monthly(value),
            },
          },
        }
      : premises;
  const base = document.incomeCapitalization!;
  const { confirm } = bench({
    ...document,
    incomeCapitalization: {
      ...base,
      capitalizationRate: { ...base.capitalizationRate, ...monthly('0.0065') },
    },
    incomeScenarios: {
      ...scenarios,
      adverse: { ...scenarios.adverse, premises: atRate(scenarios.adverse.premises, '0.0080') },
    },
  });
  const family = within(screen.getAllByRole('group', { name: 'Capitalização da renda' })[0]!);
  fireEvent.change(family.getByRole('textbox', { name: 'Taxa efetiva (fração; 0.01 = 1%)' }), {
    target: { value: '0.08' },
  });
  fireEvent.change(family.getByRole('combobox', { name: 'Período' }), {
    target: { value: 'annual' },
  });
  setBaseRent('1200');
  fireEvent.click(
    screen.getByRole('button', { name: 'Readotar as premissas do base (cenário adverso)' }),
  );

  const table = within(
    screen.getByRole('table', { name: 'Diferença para o base: cenário adverso' }),
  );
  expect(table.getByRole('row', { name: /Taxa de capitalização/ })).toHaveTextContent(
    'TaxaTaxa de capitalização0,08 anual0,0080 mensalNão se aplica: períodos diferentes',
  );
  const written = await confirm();
  const adverse = written.incomeScenarios!.adverse.premises;
  expect(adverse.family === 'capitalization' && adverse.capitalization.capitalizationRate).toEqual(
    expect.objectContaining(monthly('0.0080')),
  );
});

it('sem família declarada, não oferece cenários', () => {
  editor(newDocument(true));
  expect(screen.queryByRole('button', { name: 'Declarar cenários' })).toBeNull();
  expect(screen.getByText(/Declare antes/)).toBeVisible();
});

it('declara cenários só sobre famílias do caso, com sensibilidade e escolha', () => {
  const document = {
    ...newDocument(true),
    baseDate: '2026-11-21',
    incomeCapitalization: newIncomeCapitalization('2026-11-21'),
    involutive: newInvolutive('2026-11-21'),
  } as RuntimeDocument;
  const state = editor(document);
  const family = screen.getByRole('combobox', { name: 'Família' });
  expect(
    within(family)
      .getAllByRole('option')
      .map(option => option.getAttribute('value')),
  ).toEqual(['capitalization', 'involutive']);
  fireEvent.change(family, { target: { value: 'involutive' } });
  fireEvent.click(screen.getByRole('button', { name: 'Declarar cenários' }));
  expect(state.value()).toEqual(newIncomeScenarios(document, 'involutive'));
  expect(state.value()?.economicNature.kind).toBe('hypothetical_urban_land');
  state.rerender();

  fireEvent.change(screen.getByRole('combobox', { name: 'Natureza' }), {
    target: { value: 'autonomous_enterprise' },
  });
  state.rerender();
  fireEvent.click(screen.getByRole('button', { name: 'Acrescentar sensibilidade' }));
  state.rerender();
  const sensitivity = within(screen.getByRole('group', { name: 'Sensibilidade sensibilidade-1' }));
  expect(
    sensitivity
      .getByRole('combobox', { name: 'Dimensão' })
      .querySelectorAll('option'),
  ).toHaveLength(7);
  fireEvent.change(sensitivity.getByRole('combobox', { name: 'Dimensão' }), {
    target: { value: 'absorption' },
  });
  state.rerender();
  fireEvent.change(screen.getByRole('combobox', { name: 'Cenário escolhido' }), {
    target: { value: 'adverse' },
  });
  state.rerender();
  fireEvent.change(screen.getByRole('textbox', { name: 'Profissional responsável' }), {
    target: { value: 'Responsável Técnico' },
  });

  const value = state.value();
  expect(value?.economicNature.kind).toBe('autonomous_enterprise');
  expect(value?.sensitivities.map(item => [item.id, item.dimension])).toEqual([
    ['sensibilidade-1', 'absorption'],
  ]);
  expect(value?.choice).toMatchObject({
    scenario: 'adverse',
    professionalName: 'Responsável Técnico',
  });
  expect(() => Schema.decodeUnknownSync(incomeScenariosSchema)(value)).not.toThrow();
});

it('analisa os cenários da revisão confirmada só quando pedido e exporta o laudo', async () => {
  let calls = 0;
  let exports = 0;
  const client = createMemoryClient({
    overrides: {
      incomeScenarios: async () => {
        calls += 1;
        return report;
      },
      exportIncomeScenariosDocx: async () => {
        exports += 1;
        return { exported: true, path: 'C:/laudos/cenarios.docx', sha256: '1'.repeat(64), sizeBytes: 10 };
      },
    },
  });
  const document = {
    ...newDocument(true),
    involutive: newInvolutive('2026-11-21'),
  } as RuntimeDocument;
  const appraisal = {
    id: '00000000-0000-4000-8000-000000000003',
    revision: 3,
    document: { ...document, incomeScenarios: newIncomeScenarios(document, 'involutive') },
    documentHash: '0'.repeat(64),
    updatedAt: '2026-12-11T00:00:00Z',
  } as RuntimeAppraisal;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <IncomeScenariosRead client={client} appraisal={appraisal} dirty={false} />
    </QueryClientProvider>,
  );
  expect(calls).toBe(0);
  fireEvent.click(screen.getByRole('button', { name: 'Analisar os cenários da revisão 3' }));
  expect(await screen.findByRole('region', { name: 'Análise dos cenários' })).toBeVisible();
  expect(calls).toBe(1);
  fireEvent.click(screen.getByRole('button', { name: 'Exportar o laudo de cenários (DOCX)' }));
  expect(await screen.findByText(/cenarios\.docx/)).toBeVisible();
  expect(exports).toBe(1);
});

it('o cliente em memória não inventa cenários sem núcleo', async () => {
  await expect(createMemoryClient().incomeScenarios('x', 1)).rejects.toThrow(/indisponíve/);
});
