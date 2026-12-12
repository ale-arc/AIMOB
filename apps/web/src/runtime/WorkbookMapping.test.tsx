import { render, screen } from '@testing-library/react';
import { expect, it } from '#test';
import { newDocument } from './document';
import type { MappingDraft } from './import-mapping';
import { ColumnMappingEditor } from './WorkbookMapping';

it('coluna sem unidade a declarar diz por quê, em vez de "—"', () => {
  const draft: MappingDraft = {
    columns: { Código: { target: 'id', unit: '', hint: '' } },
    source: 'auto',
    signature: null,
    stateEncoding: 'canonical',
  };
  render(
    <ColumnMappingEditor
      document={newDocument(true)}
      table={{ headers: ['Código', 'Bairro'], rows: [['E1', 'Centro']] }}
      draft={draft}
      disabled={false}
      confirmed={false}
      onChange={() => {}}
      onConfirm={() => {}}
      onForget={() => {}}
    />,
  );
  const row = (header: string) => screen.getByRole('rowheader', { name: header }).closest('tr')!;
  expect(row('Código')).toHaveTextContent('Sem unidade: o destino não é numérico.');
  expect(row('Bairro')).toHaveTextContent('Sem unidade: destino pendente.');
  expect(screen.getByRole('table')).not.toHaveTextContent('—');
});
