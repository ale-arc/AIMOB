import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from '#test';
import { createMemoryClient, type ReportKind, type ReportReadiness, type ReportRecord } from '../client';
import { ReportModalityPanel } from './ReportModality';
import { reportModalityLabel, targetStep } from './report-modality';

const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const decisionId = '4a77d372-31db-4129-8761-0dcb4a8419ff';

function readiness(kind: ReportKind): ReportReadiness {
  return {
    modality: kind,
    profiles: [
      {
        profileId: 'NBR14653-2',
        profileVersion: '2011.v5',
        profileHash: 'b'.repeat(64),
        validationStatus: 'pending_professional_review',
      },
    ],
    requirements: [
      {
        id: 'method_procedure',
        label: 'Método, procedimento e justificativa da escolha',
        references: [
          {
            profileId: 'NBR14653-1',
            referenceId: 'NBR1-9',
            itemId: 'method_and_choice_justification',
            key: 'method_and_choice_justification',
            clause: 'NBR 14653-1:2019, 9',
          },
          {
            profileId: 'NBR14653-2',
            referenceId: 'NBR2-10.1',
            itemId: 'g',
            key: 'method_procedure',
            clause: 'NBR 14653-2:2011, 10.1 g',
          },
        ],
        evidence: 'manual',
        state: 'pending',
        reason: 'justificativa da escolha do método e do procedimento não registrada',
        target: { kind: 'field', field: 'methodJustification' },
      },
      {
        id: 'professional_signature',
        label: 'Qualificação e assinatura do responsável técnico',
        references: [],
        state: 'professional',
        reason: 'Qualificação e assinatura do responsável técnico, apostas fora do software.',
      },
    ],
    refusals:
      kind === 'simplified'
        ? [
            {
              clause: 'NBR 14653-2:2011, 9.2.1.1 a',
              reason: 'O enquadramento registrado na decisão é Grau III, que exige laudo na modalidade completa',
              target: { kind: 'decision' },
            },
          ]
        : [],
    canGenerate: false,
  };
}

it('mostra a lista da modalidade escolhida, bloqueia a geração e leva à pendência', async () => {
  const reportReadiness = vi.fn(async (_a: string, _d: string, kind: ReportKind) => readiness(kind));
  const client = createMemoryClient({ overrides: { reportReadiness } });
  const onNavigate = vi.fn();
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <ReportModalityPanel
        client={client}
        appraisalId={appraisalId}
        decisionId={decisionId}
        disabled={false}
        onGenerate={() => {}}
        onNavigate={onNavigate}
      />
    </QueryClientProvider>,
  );

  await screen.findByText('justificativa da escolha do método e do procedimento não registrada');
  expect(reportReadiness).toHaveBeenCalledWith(appraisalId, decisionId, 'full');
  expect(screen.getByText(/NBR 14653-1:2019, 9; NBR 14653-2:2011, 10.1 g/)).toBeInTheDocument();
  expect(screen.getByText('A cargo do profissional')).toBeInTheDocument();
  expect(screen.getByText(/não uma conferência normativa/)).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Gerar laudo DOCX' })).toBeDisabled();

  fireEvent.click(screen.getByRole('button', { name: 'Ir para Modelos' }));
  expect(onNavigate).toHaveBeenCalledWith({ kind: 'field', field: 'methodJustification' });

  fireEvent.click(screen.getByLabelText('Simplificado'));
  await waitFor(() => expect(reportReadiness).toHaveBeenCalledWith(appraisalId, decisionId, 'simplified'));
  expect(await screen.findByRole('alert')).toHaveTextContent('Grau III');
});

it('leva cada destino à sua etapa e rotula laudos anteriores como completos de versão anterior', () => {
  expect(targetStep({ kind: 'field', field: 'requester' })).toBe('Dossiê');
  expect(targetStep({ kind: 'field', field: 'sample' })).toBe('Amostra');
  expect(targetStep({ kind: 'field', field: 'modelCoherence' })).toBe('Resultado');
  expect(targetStep({ kind: 'subject', subjectId: decisionId })).toBe('Dossiê');
  expect(targetStep({ kind: 'framing' })).toBe('Laudo');

  const base: ReportRecord = {
    id: decisionId,
    decisionId,
    executionId: decisionId,
    assemblyHash: 'a'.repeat(64),
    status: 'ready',
    artifact: null,
  };
  expect(reportModalityLabel(base)).toBe('Completo (versão anterior)');
  expect(reportModalityLabel({ ...base, seal: { assemblyVersion: 2 } })).toBe(
    'Completo (versão anterior)',
  );
  expect(reportModalityLabel({ ...base, seal: { assemblyVersion: 3, modality: 'full' } })).toBe(
    'Completo',
  );
});
