import { useState } from 'react';
import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { expect, it } from '#test';
import { runtimeModelSearchSchema, type RuntimeModelSearch } from '@aimob/contracts';
import { ModelSearchConfigEditor } from './ModelSearchConfig';

const regressors = [
  { key: 'area', label: 'Área' },
  { key: 'localizacao', label: 'Localização' },
];

function Harness({ onValue }: { onValue: (value: RuntimeModelSearch | undefined) => void }) {
  const [value, setValue] = useState<RuntimeModelSearch | undefined>();
  const store = (next: RuntimeModelSearch | undefined) => {
    setValue(next);
    onValue(next);
  };
  return (
    <ModelSearchConfigEditor
      value={value}
      dependentTransformation="sqrt"
      regressors={regressors}
      disabled={false}
      onChange={store}
      onRemove={() => store(undefined)}
    />
  );
}

it('parte dos padrões históricos e grava a busca declarada no rascunho', () => {
  let saved: RuntimeModelSearch | undefined;
  render(<Harness onValue={value => (saved = value)} />);
  expect(screen.getByText(/orçamento de 100 ajustes/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Configurar a busca' }));
  expect(saved).toEqual({
    version: 1,
    dependentTransformations: ['sqrt'],
    transformsByVariable: {
      area: ['identity', 'log', 'inverse', 'sqrt'],
      localizacao: ['identity', 'log', 'inverse', 'sqrt'],
    },
    budget: 100,
    maximumVariables: 2,
    resultLimit: 10,
    rankingCriterion: 'aicc',
  });

  const location = screen.getByRole('group', { name: 'Transformações de Localização' });
  fireEvent.click(within(location).getByLabelText('Quadrática'));
  expect(saved?.transformsByVariable.localizacao).toEqual([
    'identity',
    'log',
    'inverse',
    'square',
    'sqrt',
  ]);
  fireEvent.change(screen.getByLabelText('Orçamento (ajustes)'), { target: { value: '240' } });
  expect(saved?.budget).toBe(240);
  fireEvent.change(screen.getByLabelText('Critério de ordenação'), {
    target: { value: 'adjusted_r_squared' },
  });
  expect(saved?.rankingCriterion).toBe('adjusted_r_squared');
  expect(() => Schema.decodeUnknownSync(runtimeModelSearchSchema)(saved)).not.toThrow();

  fireEvent.click(screen.getByRole('button', { name: 'Voltar aos padrões' }));
  expect(saved).toBeUndefined();
});

it('com mais de uma escala de Y ordena pelo AICc e bloqueia R² ajustado e F', () => {
  let saved: RuntimeModelSearch | undefined;
  render(<Harness onValue={value => (saved = value)} />);
  fireEvent.click(screen.getByRole('button', { name: 'Configurar a busca' }));
  fireEvent.change(screen.getByLabelText('Critério de ordenação'), { target: { value: 'f_statistic' } });
  const scales = screen.getByRole('group', { name: 'Escalas de Y buscadas' });
  fireEvent.click(within(scales).getByLabelText('Log natural'));
  expect(saved?.dependentTransformations).toEqual(['log', 'sqrt']);
  expect(saved?.rankingCriterion).toBe('aicc');
  expect(screen.getByRole('option', { name: 'F (uma escala de Y)' })).toBeDisabled();
  expect(screen.getByText(/AICc devolvido à escala original/)).toBeInTheDocument();
});
