import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { Schema } from 'effect';
import {
  factorDocumentaryFramingSchema,
  factorMeanIntervalResultSchema,
  runtimeFramingReviewSchema,
  type FactorDocumentaryFraming,
  type FactorMeanIntervalResult,
  type RuntimeExecution,
} from '@aimob/contracts';
import { expect, it, vi } from '#test';
import { createMemoryClient } from '../client';
import { panelRegistryProbe } from '../test/panel-registry';
import framingWire from './fixtures/factor-documentary-framing-fa.json';
import reviewWire from './fixtures/factor-framing-review-fa.json';
import resultWire from './fixtures/factor-mean-interval-fa.json';
import { FactorFramingPanel } from './FactorFramingPanel';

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
  result,
} as unknown as RuntimeExecution;

function renderPanel({
  plan = framing,
  own = result,
  onRecord = async () => {},
}: {
  plan?: FactorDocumentaryFraming;
  own?: FactorMeanIntervalResult;
  onRecord?: (input: unknown) => Promise<void>;
} = {}) {
  const { Registry, drafts } = panelRegistryProbe();
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Registry>
        <FactorFramingPanel
          client={createMemoryClient({
            overrides: { factorDocumentaryFraming: async () => plan },
          })}
          execution={execution}
          result={own}
          professional="Avaliadora DEMO"
          registration="CREA-DEMO 123"
          editable
          evidenceFiles={[]}
          onRecord={onRecord}
        />
      </Registry>
    </QueryClientProvider>,
  );
  return { drafts };
}
const choose = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
const submit = () =>
  fireEvent.click(screen.getByRole('button', { name: 'Registrar avaliação da fundamentação' }));

it('envia o grau dos itens 1 e 3 com a justificativa e as referências da Tabela 3', async () => {
  const onRecord = vi.fn(async (_input: unknown) => {});
  const { drafts } = renderPanel({ onRecord });
  // Nenhum grau vem pré-selecionado, e os itens automáticos só mostram o do motor.
  expect(await screen.findByLabelText('Grau do item 1')).toHaveValue('');
  expect(screen.getByLabelText('Grau do item 3')).toHaveValue('');
  expect(screen.queryByLabelText('Grau do item 2')).toBeNull();
  choose('Grau do item 1', 'II');
  choose('Justificativa do item 1', 'Dossiê conferido na vistoria.');
  choose('Grau do item 3', 'I');
  choose('Justificativa do item 3', 'Anúncios conferidos na origem.');
  choose('Grau final de fundamentação', 'I');
  choose('Justificativa do enquadramento', 'Enquadramento pelos quatro itens.');
  submit();
  await waitFor(() => expect(onRecord).toHaveBeenCalled());
  expect(onRecord.mock.calls[0]![0]).toMatchObject({
    executionId: execution.id,
    subjectId: result.subject_property_id,
    resultHash: execution.resultHash,
    profileHash: framing.source.profile.profileHash,
    finalGrade: 'I',
    itemJudgments: [
      {
        itemId: '1',
        grade: 'II',
        justification: 'Dossiê conferido na vistoria.',
        references: ['NBR2-9.2.2-T3:item1'],
      },
      { itemId: '3', grade: 'I', references: ['NBR2-9.2.2-T3:item3'] },
    ],
    diagnosticReviews: [],
    additionalRequirements: [],
    precisionJustification: null,
  });
  // Registrado, o texto deixa de ser rascunho.
  await waitFor(() => expect(drafts()).toEqual({}));
});

it('mostra a recusa do núcleo e conserva o rascunho', async () => {
  const { drafts } = renderPanel({
    onRecord: async () => {
      throw new Error('Confira o item 3.');
    },
  });
  await screen.findByLabelText('Grau do item 1');
  choose('Justificativa do item 1', 'Em redação.');
  submit();
  expect(await screen.findByRole('alert')).toHaveTextContent('Confira o item 3.');
  expect(Object.keys(drafts())).toEqual([
    `framing:${execution.id}/${execution.resultHash}/${result.subject_property_id}`,
  ]);
});

it('limita o item 1 na situação paradigma, pede 9.2.2.1 no Grau III e justifica precisão sem grau', async () => {
  const plan = structuredClone(framing) as unknown as {
    table3: { items: { gradeCeiling: string | null }[] };
  };
  plan.table3.items[0]!.gradeCeiling = 'I';
  const wide = {
    ...result,
    meanInterval: {
      ...result.meanInterval,
      precision: { ...result.meanInterval.precision, qualifiedGrade: 'not_enquadrado' as const },
    },
  };
  const onRecord = vi.fn(async (_input: unknown) => {});
  renderPanel({ plan: plan as unknown as FactorDocumentaryFraming, own: wide, onRecord });
  const first = await screen.findByLabelText('Grau do item 1');
  expect([...first.querySelectorAll('option')].map(option => option.value)).toEqual(['', 'I']);
  choose('Justificativa da precisão', 'Amplitude acima de 50%, ver diagnóstico de mercado.');
  choose('Grau final de fundamentação', 'III');
  choose('Modalidade de laudo completo', 'Laudo completo desta avaliação.');
  submit();
  await waitFor(() => expect(onRecord).toHaveBeenCalled());
  const sent = onRecord.mock.calls[0]![0] as {
    additionalRequirements: { key: string }[];
    precisionJustification: { references: string[] };
  };
  expect(sent.additionalRequirements.map(item => item.key)).toEqual(
    framing.table4.gradeIIIRequirements.map(item => item.key),
  );
  expect(sent.precisionJustification.references).toEqual(['NBR2-9.2.3-T5']);
});

it('o julgamento que o núcleo sela é lido pelo contrato do cliente', () => {
  const review = Schema.decodeUnknownSync(runtimeFramingReviewSchema)(reviewWire);
  expect(review.document.method).toBe('factors');
  expect(review.document.framing.final_grade).toBe('II');
});

it('recusa o plano de outra execução', async () => {
  renderPanel({ plan: { ...framing, source: { ...framing.source, revision: 99 } } });
  expect(await screen.findByRole('alert', {}, { timeout: 3000 })).toHaveTextContent(
    'diverge da execução congelada',
  );
});
