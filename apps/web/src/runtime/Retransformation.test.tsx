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

it('oferece o smearing para toda Y transformada e pede só a variância constante', () => {
  let value: RuntimeRetransformation | undefined;
  const editor = (scale: string) => (
    <RetransformationEditor
      value={value}
      dependentTransformation={scale}
      disabled={false}
      onChange={next => {
        value = next;
      }}
      onRemove={() => {
        value = undefined;
      }}
    />
  );
  const smearing = () =>
    screen.getByRole<HTMLOptionElement>('option', { name: /smearing de Duan/ });
  const view = render(editor('identity'));
  expect(screen.getByLabelText<HTMLSelectElement>('Estimador').value).toBe('inverse_function');
  expect(smearing().disabled).toBe(true);
  expect(screen.getByText('O smearing de Duan exige Y transformada.')).toBeTruthy();
  view.rerender(editor('sqrt'));
  expect(smearing().disabled).toBe(false);
  fireEvent.change(screen.getByLabelText('Estimador'), { target: { value: 'smearing' } });
  view.rerender(editor('sqrt'));
  expect(screen.queryByLabelText('Justificativa da normalidade dos erros')).toBeNull();
  const variance = screen.getByLabelText('Justificativa da variância constante dos erros');
  fireEvent.change(variance, { target: { value: 'Resíduos sem tendência com o ajustado.' } });
  fireEvent.blur(variance);
  expect(value).toEqual({
    method: 'smearing',
    assumptions: { constantVarianceJustification: 'Resíduos sem tendência com o ajustado.' },
  });
  fireEvent.change(screen.getByLabelText('Estimador'), { target: { value: 'inverse_function' } });
  expect(value).toBeUndefined();
});

it('mostra a pendência da retransformação que a execução congelou', () => {
  const result = {
    retransformation_contract: { version: '1.1.0', sha256: 'a'.repeat(64) },
    retransformation_details: {
      estimand: 'Média condicional de Y por smearing de Duan.',
      formula: '(1/n) Σ g⁻¹(μ̂ + eᵢ)',
      limitations: [],
      memory: [],
      pending: { key: 'run.retransformation', reason: 'White rejeita a variância constante.' },
    },
  } as unknown as RegressionMethodResult;
  render(<RetransformationEvidence result={result} />);
  expect(screen.getByRole('note').textContent).toBe(
    'Pendência para o laudo: White rejeita a variância constante.',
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
