import { fireEvent, render, screen } from '@testing-library/react';
import type { RegressionMethodResult, RuntimeInferenceScope } from '@aimob/contracts';
import { expect, it, vi } from '#test';
import { InferenceEvidencePanel, InferenceScopeEditor } from './InferenceScope';

const hash = 'a'.repeat(64);

it('registra a origem prévia e a sequência serial por elemento ativo', () => {
  let scope: RuntimeInferenceScope | undefined;
  const onChange = vi.fn((next: RuntimeInferenceScope) => {
    scope = next;
  });
  const view = render(
    <InferenceScopeEditor
      scope={undefined}
      activeIds={['E-1', 'E-2']}
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  fireEvent.change(screen.getByLabelText('Origem das escolhas para inferência'), {
    target: { value: 'pre_specified' },
  });
  expect(scope?.selection.kind).toBe('pre_specified');
  view.rerender(
    <InferenceScopeEditor
      scope={scope}
      activeIds={['E-1', 'E-2']}
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Declarar sequência serial' }));
  fireEvent.change(screen.getByLabelText('Identificação da sequência serial'), {
    target: { value: 'Ofertas mensais' },
  });
  fireEvent.change(screen.getByLabelText('Chave de ordenação serial'), {
    target: { value: 'mês' },
  });
  fireEvent.change(screen.getByLabelText('O modelo contém a dependente defasada?'), {
    target: { value: 'no' },
  });
  fireEvent.change(screen.getByLabelText('Posição serial de E-1'), { target: { value: '1' } });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar sequência no rascunho' }));
  expect(screen.getByRole('alert')).toHaveTextContent('Informe a posição serial de E-2.');
  fireEvent.change(screen.getByLabelText('Posição serial de E-2'), { target: { value: '2,5' } });
  fireEvent.click(screen.getByRole('button', { name: 'Registrar sequência no rascunho' }));
  expect(scope?.serial).toEqual({
    sequence: 'Ofertas mensais',
    orderingKey: 'mês',
    positions: { 'E-1': 1, 'E-2': 2.5 },
    containsLaggedDependent: false,
  });
});

it('mostra a evidência congelada sem promover a declaração a qualificação', () => {
  const result = {
    policy_document: {
      policyId: 'statistical-policy',
      policyVersion: '1.2.0',
      policyHash: hash,
      classification: 'reference',
      label: 'Política estatística de referência — prática consagrada, não normativa',
    },
    inference_scope: {
      contract: {
        version: '1.0.0',
        sha256: 'a008742781ead8f4554f7a37dbd18a238b1a39aab252a1c9925918392c84a16f',
      },
      serial: {
        status: 'out_of_scope',
        reason: 'A sequência serial possui empate na ordenação.',
        orderedElementIds: ['E-1', 'E-2'],
        spacing: null,
        statisticalQualification: 'not_established_by_declaration',
        declaredScope: {
          sequence: 'Ofertas',
          orderingKey: 'mês',
          positions: { 'E-1': 1, 'E-2': 1 },
          containsLaggedDependent: false,
        },
      },
      selection: {
        provenance: {
          declaration: { kind: 'unknown' },
          modelHash: hash,
          estimationSampleHash: hash,
          knownSameSampleSelection: true,
        },
        preSpecifiedScope: false,
        qualification: 'not_established_by_declaration',
        reason: 'Seleção material na mesma amostra permanece fora da garantia.',
      },
    },
  } as unknown as RegressionMethodResult;
  render(<InferenceEvidencePanel result={result} />);
  expect(screen.getByText('Origem desconhecida')).toBeVisible();
  expect(screen.getByText(/Há seleção material conhecida na mesma amostra/)).toBeVisible();
  expect(screen.getByText('Sequência fora do escopo serial inicial')).toBeVisible();
  expect(screen.getByText('A sequência serial possui empate na ordenação.')).toBeVisible();
  expect(screen.getByText(/versão 1.2.0/)).toBeInTheDocument();
});

it('não completa resultado histórico com a declaração atual', () => {
  render(<InferenceEvidencePanel result={{} as RegressionMethodResult} />);
  expect(screen.getByText(/não registrado neste resultado histórico/)).toBeVisible();
});
