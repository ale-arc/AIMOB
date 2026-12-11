import { useEffect, useState } from 'react';
import { render, screen, fireEvent } from '@testing-library/react';
import type { RuntimeDocument } from '@aimob/contracts';
import { it, expect } from '#test';
import { applyPatch, newDocument } from './document';
import { VariablesPanel } from './VariablesPanel';

let latest: RuntimeDocument;
const track = (document: RuntimeDocument) => {
  latest = document;
};
function Harness({ initial }: { initial: RuntimeDocument }) {
  const [document, setDocument] = useState(initial);
  useEffect(() => track(document), [document]);
  return (
    <VariablesPanel
      document={document}
      disabled={false}
      onChange={patch => setDocument(previous => applyPatch(previous, patch))}
    />
  );
}

it('adiciona do catálogo com um clique e marca o que já está no modelo', () => {
  render(<Harness initial={newDocument()} />);
  expect(screen.getByRole('button', { name: 'Área total já está no modelo' })).toBeDisabled();
  fireEvent.click(screen.getByRole('button', { name: 'Adicionar Esquina' }));
  expect(latest.variables.map(v => v.key)).toEqual(['area', 'esquina']);
  expect(latest.independentVariables).toEqual(['area', 'esquina']);
  expect(latest.variables[1]?.representation).toBe('dichotomous');
});

it('cria variável só com o nome e gera a chave sozinho', () => {
  render(<Harness initial={newDocument()} />);
  fireEvent.change(screen.getByPlaceholderText('Ex.: Vista para o mar'), {
    target: { value: 'Vista para o mar' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Criar variável' }));
  expect(latest.variables.at(-1)).toEqual({
    key: 'vista_para_o_mar',
    label: 'Vista para o mar',
    unit: '',
    representation: 'quantitative',
  });
  expect(latest.independentVariables).toContain('vista_para_o_mar');
});

it('troca a dependente pelas opções prontas e liga ou desliga o uso no modelo', () => {
  render(<Harness initial={newDocument()} />);
  fireEvent.click(screen.getByRole('button', { name: /Valor total/ }));
  expect(latest.dependent.key).toBe('total_price');
  fireEvent.click(screen.getByLabelText('Usar Área no modelo'));
  expect(latest.independentVariables).toEqual([]);
  fireEvent.click(screen.getByRole('button', { name: 'Remover Área' }));
  expect(latest.variables).toEqual([]);
  expect(screen.getByText(/Nenhuma regressora ainda/)).toBeVisible();
});

const withSample = (): RuntimeDocument => {
  const document = newDocument(true);
  // Um elemento ainda sem valor da explicada: a troca não pode inventar a chave.
  return {
    ...document,
    sample: document.sample.map((item, index) => (index === 1 ? { ...item, values: { area: 65 } } : item)),
  };
};

it('renomear a explicada personalizada leva junto os valores da amostra', () => {
  const base = withSample();
  const initial: RuntimeDocument = {
    ...base,
    dependent: { key: 'aluguel', label: 'Aluguel', unit: 'R$', representation: 'quantitative' },
    sample: base.sample.map(({ values: { unit_price, ...rest }, ...item }) => ({
      ...item,
      values: unit_price === undefined ? rest : { ...rest, aluguel: unit_price },
    })),
  };
  render(<Harness initial={initial} />);
  fireEvent.change(screen.getByLabelText('Nome da variável explicada'), {
    target: { value: 'Aluguel mensal' },
  });
  expect(latest.dependent.key).toBe('aluguel_mensal');
  expect(latest.sample[0]?.values).toEqual({ area: 60, aluguel_mensal: 6000 });
  expect(latest.sample[1]?.values).toEqual({ area: 65 });
});

it('trocar a explicada com valores lançados pede confirmação e só então leva os valores', () => {
  render(<Harness initial={withSample()} />);
  fireEvent.click(screen.getByRole('button', { name: /Valor total/ }));
  expect(latest.dependent.key).toBe('unit_price');
  expect(screen.getByRole('alert')).toHaveTextContent(/5 elementos da amostra/);
  fireEvent.click(screen.getByRole('button', { name: 'Manter Valor unitário' }));
  expect(screen.queryByRole('alert')).toBeNull();
  expect(latest.dependent.key).toBe('unit_price');

  fireEvent.click(screen.getByRole('button', { name: /Valor total/ }));
  fireEvent.click(screen.getByRole('button', { name: 'Trocar para Valor total' }));
  expect(latest.dependent.key).toBe('total_price');
  expect(latest.sample[0]?.values).toEqual({ area: 60, total_price: 6000 });
  expect(latest.sample[1]?.values).toEqual({ area: 65 });
  expect(latest.sample.some(item => 'unit_price' in item.values)).toBe(false);
});

it('trocar a explicada sem valores lançados não pede confirmação', () => {
  render(<Harness initial={newDocument()} />);
  fireEvent.click(screen.getByRole('button', { name: /Valor total/ }));
  expect(screen.queryByRole('alert')).toBeNull();
  expect(latest.dependent.key).toBe('total_price');
});

it('recusa coluna repetida ao ajustar a chave', () => {
  render(<Harness initial={newDocument()} />);
  fireEvent.click(screen.getByRole('button', { name: 'Ajustar' }));
  const key = screen.getByLabelText(/Coluna na planilha/);
  fireEvent.change(key, { target: { value: 'unit_price' } });
  fireEvent.blur(key);
  expect(screen.getByText(/já pertence a outra variável/)).toBeVisible();
  expect(latest.variables[0]?.key).toBe('area');
});

/** Caso com bairro (texto), área em m² e três categorias lançadas na amostra. */
const withNeighbourhood = (): RuntimeDocument => {
  const document = newDocument(true);
  const bairros = ['Centro', 'Savassi', 'Prado', 'Centro', 'Savassi', 'Prado'];
  return {
    ...document,
    variables: [
      { key: 'area', label: 'Área', unit: 'm²', representation: 'quantitative' },
      { key: 'bairro', label: 'Bairro', unit: '', representation: 'text' },
    ],
    sample: document.sample.map((item, index) => ({ ...item, textValues: { bairro: bairros[index] ?? '' } })),
  };
};

it('não pré-seleciona categoria nem base de Y, nem mesmo a variável área em m²', () => {
  render(<Harness initial={withNeighbourhood()} />);
  const radios = screen.getAllByRole('radio');
  expect(radios.every(radio => !(radio as HTMLInputElement).checked)).toBe(true);
  const base = screen.getByLabelText('Variável-base') as HTMLSelectElement;
  expect(base.value).toBe('');
  expect([...base.options].map(option => option.text)).toEqual(['Nenhuma declarada', 'Área (m²)']);
  expect(latest.baseVariable).toBeUndefined();
  expect(latest.dependentCategory).toBeUndefined();

  fireEvent.click(screen.getByLabelText(/Valor unitário \(por unidade da base\)/));
  expect(latest.dependentCategory).toBe('unit');
  expect(latest.baseVariable).toBeUndefined();
  expect(screen.getByRole('status')).toHaveTextContent(/declare a variável-base/);
  fireEvent.change(base, { target: { value: 'area' } });
  expect(latest.baseVariable).toBe('area');
  fireEvent.change(base, { target: { value: '' } });
  expect('baseVariable' in latest).toBe(false);
});

it('variável de texto é criada fora do modelo e não pode ser ligada como regressora', () => {
  render(<Harness initial={newDocument()} />);
  fireEvent.change(screen.getByPlaceholderText('Ex.: Vista para o mar'), { target: { value: 'Endereço' } });
  fireEvent.change(screen.getByLabelText('Tipo'), { target: { value: 'text' } });
  fireEvent.click(screen.getByRole('button', { name: 'Criar variável' }));
  expect(latest.variables.at(-1)).toMatchObject({ key: 'endereco', representation: 'text' });
  expect(latest.independentVariables).not.toContain('endereco');
  expect(screen.getByLabelText('Usar Endereço no modelo')).toBeDisabled();
});

it('codificação binária gera k−1 dicotômicas derivadas com referência, como agrupamento', () => {
  render(<Harness initial={withNeighbourhood()} />);
  fireEvent.change(screen.getByLabelText('Variável de origem'), { target: { value: 'bairro' } });
  fireEvent.change(screen.getByLabelText('Categoria de referência'), { target: { value: 'Centro' } });
  expect(screen.getByText('3 categorias geram 2 dicotômicas derivadas.')).toBeVisible();
  fireEvent.click(screen.getByRole('button', { name: 'Gerar dicotômicas' }));
  const derived = latest.variables.filter(v => v.derivation);
  expect(derived.map(v => v.derivation)).toEqual([
    { kind: 'indicator', source: 'bairro', category: 'Prado' },
    { kind: 'indicator', source: 'bairro', category: 'Savassi' },
  ]);
  expect(derived.every(v => v.representation === 'dichotomous')).toBe(true);
  expect(latest.groupings).toEqual([
    { key: 'bairro', label: 'Bairro', source: 'bairro', reference: 'Centro', members: derived.map(v => v.key) },
  ]);
  expect(screen.getByText(/1 quando Bairro = Prado/)).toBeVisible();
});

it('declara sinal esperado, descrição, distribuição e casas decimais sem tocar nos valores', () => {
  const initial = newDocument(true);
  render(<Harness initial={initial} />);
  fireEvent.click(screen.getByRole('button', { name: 'Ajustar' }));
  fireEvent.change(screen.getByLabelText('Sinal esperado'), { target: { value: 'negative' } });
  fireEvent.change(screen.getByLabelText('Distribuição'), { target: { value: 'continuous' } });
  fireEvent.change(screen.getByLabelText('Casas decimais de exibição'), { target: { value: '0' } });
  fireEvent.change(screen.getByLabelText('Descrição'), { target: { value: 'Área privativa' } });
  expect(latest.variables[0]).toMatchObject({
    expectedSign: 'negative',
    distribution: 'continuous',
    decimals: 0,
    description: 'Área privativa',
  });
  expect(latest.sample).toEqual(initial.sample);
  expect(screen.getByText(/sinal esperado: negativo/)).toBeVisible();
  fireEvent.change(screen.getByLabelText('Sinal esperado'), { target: { value: '' } });
  expect('expectedSign' in (latest.variables[0] ?? {})).toBe(false);
});

it('dois agrupamentos no modelo mostram a pendência até a verificação ser registrada', () => {
  const base = withNeighbourhood();
  const initial: RuntimeDocument = {
    ...base,
    variables: [
      ...base.variables,
      { key: 'a', label: 'Bairro = Prado', unit: '', representation: 'dichotomous', derivation: { kind: 'indicator', source: 'bairro', category: 'Prado' } },
      { key: 'b', label: 'Esquina', unit: '', representation: 'dichotomous' },
    ],
    independentVariables: ['area', 'a', 'b'],
    groupings: [
      { key: 'bairro', label: 'Bairro', source: 'bairro', reference: 'Centro', members: ['a'] },
      { key: 'esquina', label: 'Esquina', members: ['b'] },
    ],
  };
  render(<Harness initial={initial} />);
  expect(screen.getByText(/2 agrupamentos no modelo/)).toBeVisible();
  fireEvent.change(screen.getByLabelText(/Verificação de interações/), {
    target: { value: 'Interação verificada em modelo auxiliar.' },
  });
  expect(latest.interactionVerification).toBe('Interação verificada em modelo auxiliar.');
});
