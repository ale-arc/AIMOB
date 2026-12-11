import { render, screen, within } from '@testing-library/react';
import { expect, it } from '#test';
import { PublishedFields } from './PublishedFields';

const valueOf = (table: HTMLElement, label: string) =>
  within(table).getByRole('rowheader', { name: label }).nextElementSibling;

it('achata os campos publicados em linhas rotuladas, sem JSON cru', () => {
  const { container } = render(
    <PublishedFields
      caption="Campos do resultado"
      value={{ status: 'ok', fit: { r2: 0.123456789, n: 12 }, flags: [true, false], note: 'texto' }}
    />,
  );
  const table = screen.getByRole('table', { name: 'Campos do resultado' });
  expect(within(table).getByRole('columnheader', { name: 'Campo' })).toHaveAttribute('scope', 'col');
  expect(valueOf(table, 'status')).toHaveTextContent('ok');
  expect(valueOf(table, 'fit.r2')).toHaveTextContent('0,12345679');
  expect(valueOf(table, 'fit.n')).toHaveTextContent('12');
  expect(valueOf(table, 'flags.0')).toHaveTextContent('sim');
  expect(valueOf(table, 'flags.1')).toHaveTextContent('não');
  for (const header of within(table).getAllByRole('rowheader'))
    expect(header).toHaveAttribute('scope', 'row');
  expect(container.querySelector('pre')).toBeNull();
  expect(container.textContent).not.toContain('{');
});

it('campo ausente mostra o motivo publicado ao lado dele', () => {
  render(
    <PublishedFields
      caption="Leituras"
      value={{
        white: { p_value: null, unavailable_reason: 'Graus de liberdade insuficientes.' },
        dw: { p_value: null, p_value_unavailable_reason: 'Série não ordenada.' },
        bp: { p_value: null },
      }}
    />,
  );
  const table = screen.getByRole('table', { name: 'Leituras' });
  expect(valueOf(table, 'white.p_value')).toHaveTextContent(
    'Indisponível: Graus de liberdade insuficientes.',
  );
  expect(valueOf(table, 'dw.p_value')).toHaveTextContent('Indisponível: Série não ordenada.');
  expect(valueOf(table, 'bp.p_value')).toHaveTextContent('Indisponível: sem valor publicado');
});

it('lista e objeto vazios dizem o que são, e nada publicado vira aviso', () => {
  render(<PublishedFields caption="Vazios" value={{ rounds: [], extra: {} }} />);
  const table = screen.getByRole('table', { name: 'Vazios' });
  expect(valueOf(table, 'rounds')).toHaveTextContent('Lista vazia');
  expect(valueOf(table, 'extra')).toHaveTextContent('Sem campos publicados');
  render(<PublishedFields caption="Nada" value={null} />);
  expect(screen.getByText('Nada: nenhum campo publicado.')).toBeVisible();
});
