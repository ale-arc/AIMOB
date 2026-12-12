import { fireEvent, render, screen } from '@testing-library/react';
import type { RegressionMethodResult, RuntimeRetransformation } from '@aimob/contracts';
import { expect, it, vi } from '#test';
import { RetransformationEditor, RetransformationEvidence } from './Retransformation';

it('só oferece a média lognormal com Y em log e registra os pressupostos', () => {
  let value: RuntimeRetransformation | undefined;
  const onChange = vi.fn((next: RuntimeRetransformation) => {
    value = next;
  });
  const view = render(
    <RetransformationEditor
      value={undefined}
      dependentTransformation="identity"
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  expect(screen.getByText('A média lognormal exige Y transformada em log ou log10.')).toBeTruthy();
  view.rerender(
    <RetransformationEditor
      value={undefined}
      dependentTransformation="log"
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  fireEvent.change(screen.getByLabelText('Estimador'), {
    target: { value: 'lognormal_mean' },
  });
  expect(value?.method).toBe('lognormal_mean');
  view.rerender(
    <RetransformationEditor
      value={value}
      dependentTransformation="log"
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  const normal = screen.getByLabelText('Justificativa da normalidade dos erros');
  fireEvent.change(normal, {
    target: { value: 'Resíduos em log examinados no gráfico normal.' },
  });
  fireEvent.blur(normal);
  expect(value?.assumptions?.normalErrorJustification).toBe(
    'Resíduos em log examinados no gráfico normal.',
  );
});

it('mostra a região candidata sem apresentá-la como IC qualificado', () => {
  const result = {
    retransformation_contract: { version: '1.0.0', sha256: 'a'.repeat(64) },
    retransformation_details: {
      estimand: 'Média aritmética condicional sob modelo lognormal declarado (estimador plug-in).',
      formula: 'exp(μ̂ + s² / 2), s² = SSE/(n−p)',
      limitations: ['IC da média lognormal indisponível.'],
      memory: [],
    },
    projections: [
      {
        designation: 'Avaliando',
        point_estimate: 6589.72,
        lognormal_mean_interval: {
          bounds: { low: 6442.3, high: 6750 },
          unavailable_reason: null,
          coverage_statement: 'Cobertura de pelo menos 80% pela desigualdade da união.',
          eligibility: { reasons: ['Família sem qualificação independente.'] },
        },
      },
    ],
  } as unknown as RegressionMethodResult;
  render(<RetransformationEvidence result={result} />);
  expect(screen.getByText(/exp\(μ̂ \+ s² \/ 2\)/)).toBeTruthy();
  expect(screen.getByText('[6.442,30; 6.750,00]')).toBeTruthy();
  expect(screen.getByText(/Região candidata da média lognormal/)).toBeTruthy();
  expect(screen.getByText(/Não habilita precisão nem adoção/)).toBeTruthy();
});

it('não mostra nada em execução sem contrato de retransformação', () => {
  const { container } = render(<RetransformationEvidence result={{} as RegressionMethodResult} />);
  expect(container.textContent).toBe('');
});
