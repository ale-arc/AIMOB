import { useState } from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it } from '#test';
import type {
  RuntimeAppraisal,
  RuntimeSampleImportInput,
  RuntimeSampleImportPreview,
} from '@aimob/contracts';
import { createMemoryClient } from '../client';
import { newDocument } from './document';
import { Workbench } from './Workbench';

/** Planilha com uma aba de resumo, coluna A vazia, linhas em branco e marcação com asterisco. */
const exportedWorkbook = () => ({
  sheets: [
    { name: 'Resumo', rows: [['Autor', 'Exemplo']] },
    {
      name: 'Dados',
      rows: [
        [],
        ['', 'Endereço', 'Bairro', 'Área', 'Valor Unitário', ''],
        [],
        ['', 'Rua A, 10', 'Centro', '360', '900', ''],
        ['', 'Rua B, 2', 'Savassi', '400', '1.050,5', '*'],
      ],
    },
  ],
});

it('confirma a importação pela porta AimobClient e atualiza revisão/hash e amostra visíveis', async () => {
  const appraisal: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 1,
    documentHash: 'initial-hash',
    updatedAt: '2026-10-03T00:00:00Z',
    document: newDocument(),
  };
  const imported = {
    id: 'E-7',
    values: { area: 100, unit_price: 1000 },
    excluded: true,
    justification:
      'Justificativa original indisponível. Transcrição/reprodução: Reprodução da exclusão observada.',
    source: '',
  };
  const preview: RuntimeSampleImportPreview = {
    hash: 'prepared-hash',
    canConfirm: false,
    blockingIssues: [],
    before: { preserved: 0, active: 0, excluded: 0, unresolved: 0 },
    after: { preserved: 1, active: 0, excluded: 1, unresolved: 0 },
    rows: [
      {
        line: 2,
        incoming: { ...imported, justification: '' },
        current: null,
        incomingState: true,
        conflict: false,
        missingOriginalReason: true,
        issue: null,
      },
    ],
    newIds: ['E-7'],
    changedIds: [],
    removedIds: [],
    missingOriginalReasonIds: ['E-7'],
  };

  let confirmed: unknown;
  const client = createMemoryClient({
    appraisals: [appraisal],
    overrides: {
      previewSampleImport: async (_id, _expectedRevision, _input, decisions) =>
        decisions.length ? { ...preview, canConfirm: true } : preview,
      confirmSampleImport: async (
        _id,
        expectedRevision,
        input,
        previewHash,
        decisions,
        justification,
      ) => {
        confirmed = { expectedRevision, input, previewHash, decisions, justification };
        return {
          ...appraisal,
          revision: 2,
          documentHash: 'confirmed-hash',
          document: { ...appraisal.document, sample: [imported] },
        };
      },
    },
  });

  function Harness() {
    const [current, setCurrent] = useState(appraisal);
    return <Workbench client={client} appraisal={current} onSaved={setCurrent} />;
  }

  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Harness />
    </QueryClientProvider>,
  );

  fireEvent.click(screen.getByRole('button', { name: 'Amostra' }));
  fireEvent.change(screen.getByLabelText('Conteúdo CSV'), {
    target: { value: 'id;area;unit_price;estado\nE-7;100;1000;*' },
  });
  fireEvent.change(screen.getByLabelText('Coluna de estado'), { target: { value: 'estado' } });
  fireEvent.change(screen.getByLabelText('Codificação do estado'), {
    target: { value: 'asterisk' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Preparar importação' }));

  await screen.findByLabelText('Decisão para E-7');
  expect(confirmed).toBeUndefined();

  fireEvent.change(screen.getByLabelText('Decisão para E-7'), {
    target: { value: 'incoming' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa da decisão para E-7'), {
    target: { value: 'Reprodução da exclusão observada.' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa da importação'), {
    target: { value: 'Reprodução consciente da amostra exportada.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Atualizar prévia das decisões' }));

  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Confirmar importação' })).not.toBeDisabled(),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar importação' }));

  await screen.findByText('AVALIAÇÃO · REVISÃO 2');
  expect(screen.getByText('0 elementos ativos · 1 preservados')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Confirmar alterações' })).toBeDisabled();
  expect(confirmed).toMatchObject({
    expectedRevision: 1,
    previewHash: 'prepared-hash',
    decisions: [
      {
        id: 'E-7',
        choice: 'incoming',
        justification: 'Reprodução da exclusão observada.',
      },
    ],
    input: {
      mode: 'merge',
      mapping: { stateColumn: 'estado', stateEncoding: 'asterisk' },
    },
  });
});

it('importa .xls de várias abas: aba escolhida, estado com asterisco mapeado à mão e proveniência na confirmação', async () => {
  const appraisal: RuntimeAppraisal = {
    id: '4f1a7d2e-0c55-4b8e-9a51-3f0d9d2b8a10',
    revision: 1,
    documentHash: 'initial-hash',
    updatedAt: '2026-12-10T00:00:00Z',
    document: newDocument(),
  };
  const preview: RuntimeSampleImportPreview = {
    hash: 'xls-hash',
    canConfirm: false,
    blockingIssues: [],
    before: { preserved: 0, active: 0, excluded: 0, unresolved: 0 },
    after: { preserved: 2, active: 1, excluded: 1, unresolved: 0 },
    rows: [
      {
        line: 3,
        incoming: { id: 'Rua B, 2', values: { area: 400, unit_price: 1050.5 }, excluded: true, justification: '', source: '' },
        current: null,
        incomingState: true,
        conflict: false,
        missingOriginalReason: true,
        issue: null,
        duplicateOf: null,
      },
    ],
    newIds: ['Rua B, 2'],
    changedIds: [],
    removedIds: [],
    missingOriginalReasonIds: ['Rua B, 2'],
  };
  const read: Uint8Array[] = [];
  let confirmed: { input: RuntimeSampleImportInput } | undefined;
  const client = createMemoryClient({
    appraisals: [appraisal],
    overrides: {
      readWorkbook: async bytes => {
        read.push(bytes);
        return exportedWorkbook();
      },
      findImportMapping: async () => null,
      previewSampleImport: async (_id, _revision, _input, decisions) =>
        decisions.length ? { ...preview, canConfirm: true } : preview,
      confirmSampleImport: async (_id, _revision, input) => {
        confirmed = { input };
        return { ...appraisal, revision: 2, documentHash: 'xls-confirmed' };
      },
    },
  });
  function Harness() {
    const [current, setCurrent] = useState(appraisal);
    return <Workbench client={client} appraisal={current} onSaved={setCurrent} />;
  }
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <Harness />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole('button', { name: 'Amostra' }));
  fireEvent.change(screen.getByLabelText('Importar arquivo'), {
    target: { files: [new File([new Uint8Array([0xd0, 0xcf, 0x11, 0xe0])], 'exportado.xls')] },
  });

  fireEvent.click(await screen.findByLabelText(/Dados · 3 linhas/));
  await screen.findByText(/Destinos sugeridos pela chave ou pelo rótulo/);
  expect(read).toHaveLength(1);
  expect(screen.getByLabelText(/Dados · 3 linhas/)).toBeChecked();
  expect(screen.getByLabelText('Destino da coluna Coluna F')).toHaveValue('');
  fireEvent.change(screen.getByLabelText('Destino da coluna Coluna F'), { target: { value: 'state' } });
  fireEvent.change(screen.getByLabelText('Codificação do estado'), { target: { value: 'asterisk' } });
  for (const column of ['Endereço', 'Bairro']) {
    fireEvent.change(screen.getByLabelText(`Destino da coluna ${column}`), {
      target: { value: column === 'Endereço' ? 'id' : 'ignore' },
    });
  }
  fireEvent.change(screen.getByLabelText('Destino da coluna Valor Unitário'), {
    target: { value: 'variable:unit_price' },
  });
  fireEvent.click(screen.getByLabelText('Confirmo o mapeamento desta aba'));
  fireEvent.click(screen.getByRole('button', { name: 'Preparar importação' }));

  await screen.findByLabelText('Decisão para Rua B, 2');
  fireEvent.change(screen.getByLabelText('Decisão para Rua B, 2'), { target: { value: 'incoming' } });
  fireEvent.change(screen.getByLabelText('Justificativa da decisão para Rua B, 2'), {
    target: { value: 'Transcrição da marcação de não considerado da exportação.' },
  });
  fireEvent.change(screen.getByLabelText('Justificativa da importação'), {
    target: { value: 'Migração do estudo exportado pelo próprio avaliador.' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Atualizar prévia das decisões' }));
  await waitFor(() =>
    expect(screen.getByRole('button', { name: 'Confirmar importação' })).not.toBeDisabled(),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Confirmar importação' }));
  await screen.findByText('AVALIAÇÃO · REVISÃO 2');
  expect(confirmed?.input).toMatchObject({
    source: { fileName: 'exportado.xls', sheet: 'Dados' },
    mapping: {
      version: 2,
      stateEncoding: 'asterisk',
      columns: [
        { column: 'Endereço', target: { kind: 'id' } },
        { column: 'Bairro', target: { kind: 'ignore' } },
        { column: 'Área', target: { kind: 'variable', key: 'area' }, unit: 'm²' },
        { column: 'Valor Unitário', target: { kind: 'variable', key: 'unit_price' }, unit: 'R$/m²' },
        { column: 'Coluna F', target: { kind: 'state' } },
      ],
    },
  });
  expect(confirmed?.input.csv.split('\n')).toHaveLength(3);
});
