import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from '#test';
import { panelRegistryProbe } from '../test/panel-registry';
import { ExclusionDialog } from './ExclusionDialog';

const decisions = [{ elementId: 'E-3', justification: 'Resíduo studentizado acima do limiar declarado.' }];

it('recupera as justificativas em redação, nunca a confirmação individual', () => {
  const { Registry, drafts } = panelRegistryProbe();
  const onConfirm = vi.fn();
  const onCancel = vi.fn();
  const dialog = (shown: boolean) => (
    <Registry>
      {shown && (
        <ExclusionDialog mode="exclude" decisions={decisions} busy={false} onConfirm={onConfirm} onCancel={onCancel} />
      )}
    </Registry>
  );
  const view = render(dialog(true));
  const text = 'Elemento fora do mercado de referência, conferido na vistoria do entorno.';
  fireEvent.change(screen.getByLabelText('Justificativa de E-3'), { target: { value: text } });
  fireEvent.click(screen.getByRole('checkbox', { name: /Confirmo a exclusão de E-3/ }));
  expect(drafts()).toEqual({ 'exclusion:exclude:E-3': [{ elementId: 'E-3', justification: text }] });

  view.rerender(dialog(false));
  view.rerender(dialog(true));
  expect(screen.getByLabelText('Justificativa de E-3')).toHaveValue(text);
  expect(screen.getByRole('checkbox', { name: /Confirmo a exclusão de E-3/ })).not.toBeChecked();

  fireEvent.click(screen.getByRole('button', { name: 'Cancelar' }));
  expect(onCancel).toHaveBeenCalled();
  expect(onConfirm).not.toHaveBeenCalled();
  expect(drafts()).toEqual({});
});

it('confirmar entrega as justificativas e encerra o rascunho', () => {
  const { Registry, drafts } = panelRegistryProbe();
  const onConfirm = vi.fn();
  render(
    <Registry>
      <ExclusionDialog mode="restore" decisions={decisions} busy={false} onConfirm={onConfirm} onCancel={() => {}} />
    </Registry>,
  );
  const text = 'Restauração após conferir a escritura e a fonte original do anúncio.';
  fireEvent.change(screen.getByLabelText('Justificativa de E-3'), { target: { value: text } });
  fireEvent.click(screen.getByRole('checkbox', { name: /Confirmo a restauração de E-3/ }));
  fireEvent.click(screen.getByRole('button', { name: 'Restaurar 1 elemento' }));

  expect(onConfirm).toHaveBeenCalledWith([{ elementId: 'E-3', justification: text }]);
  expect(drafts()).toEqual({});
});
