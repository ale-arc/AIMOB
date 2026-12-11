import { describe, expect, it } from 'bun:test';
import { runtimeTransformLabel, runtimeTransforms } from './transform-labels';

describe('catálogo de transformações da bancada', () => {
  it('oferece as oito transformações do motor, na ordem do catálogo', () => {
    expect(runtimeTransforms.map(transform => transform.key)).toEqual([
      'identity', 'log', 'log10', 'inverse', 'square', 'sqrt', 'inverse_square', 'inverse_sqrt',
    ]);
  });

  it('rotula as inversas compostas pela fórmula', () => {
    expect(runtimeTransformLabel('inverse_square')).toBe('Inversa do quadrado (1/x²)');
    expect(runtimeTransformLabel('inverse_sqrt')).toBe('Inversa da raiz (1/√x)');
  });
});
