import { describe, expect, it } from '#test';
import { newDocument } from './document';
import {
  applyDecisions,
  isStale,
  justificationProblem,
  studentizedGuides,
  suggestedJustification,
} from './sanitation';

const origin = {
  executionId: '0b6f4a7e-6a41-4a5c-9a39-0d7f4c8f2a11',
  sampleHash: 'a'.repeat(64),
  criterion: 'studentized_residual',
  statistic: 2.4,
  threshold: 2,
};

describe('exclusão assistida', () => {
  it('recusa justificativa curta contando só caracteres não brancos', () => {
    expect(justificationProblem('a b c d e f g h i')).toContain('ao menos 10');
    expect(justificationProblem('Elemento atípico conferido.')).toBeNull();
  });

  it('pré-preenche critério, estatística, limiar e execução', () => {
    const text = suggestedJustification({
      elementId: 'E-3',
      criterionLabel: 'Resíduo studentizado de',
      statistic: 2.4137,
      threshold: 2,
      executionId: origin.executionId,
    });
    expect(text).toContain('E-3');
    expect(text).toContain('2,4137');
    expect(text).toContain('limiar 2');
    expect(text).toContain(origin.executionId);
    expect(justificationProblem(text)).toBeNull();
  });

  it('gera uma decisão por elemento, com justificativa e origem próprias', () => {
    const document = newDocument(true);
    const [first, second] = document.sample;
    const next = applyDecisions(
      document,
      [
        { elementId: first!.id, justification: ' Justificativa do primeiro. ', origin },
        { elementId: second!.id, justification: 'Justificativa do segundo.', origin },
      ],
      true,
    );
    const excluded = next.sample.filter(row => row.excluded);
    expect(excluded.map(row => row.justification)).toEqual([
      'Justificativa do primeiro.',
      'Justificativa do segundo.',
    ]);
    expect(excluded.every(row => row.sanitation?.executionId === origin.executionId)).toBe(true);
    const restored = applyDecisions(
      next,
      [{ elementId: first!.id, justification: 'Dado de origem confirmado.' }],
      false,
    );
    expect(restored.sample[0]!.excluded).toBe(false);
    expect('sanitation' in restored.sample[0]!).toBe(false);
    expect(() =>
      applyDecisions(document, [{ elementId: 'inexistente', justification: 'x'.repeat(12) }], true),
    ).toThrow();
  });

  it('trata como obsoleta a sugestão de outra amostra ou sem hash atual', () => {
    expect(isStale('a', 'a')).toBe(false);
    expect(isStale('a', 'b')).toBe(true);
    expect(isStale('a', undefined)).toBe(true);
  });

  it('rotula a faixa do gráfico pelo limiar efetivo publicado, não por ±2 fixo', () => {
    expect(studentizedGuides({ low: -2.5, high: 2.5 })).toEqual([
      { kind: 'horizontal', y: 2.5, label: '+2,5' },
      { kind: 'horizontal', y: -2.5, label: '−2,5' },
    ]);
    expect(studentizedGuides({ low: -2, high: 2 }).map(guide => guide.label)).toEqual(['+2', '−2']);
  });
});
