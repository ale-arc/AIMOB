import { fireEvent, render, screen, within } from '@testing-library/react';
import { Schema } from 'effect';
import { factorHomogenizationResultSchema } from '@aimob/contracts';
import { expect, it } from '#test';
import wire from './fixtures/factor-homogenization-fa.json';
import historicalZero from '../../../../crates/aimob-core/tests/fixtures/factor-historical-excluded-zero.json';
import { FactorHomogenizationEvidence } from './FactorHomogenization';

const decode = Schema.decodeUnknownSync(factorHomogenizationResultSchema);

it('transcreve F-A com oferta separada de parcelas e M, no mesmo conjunto, sem adoção', () => {
  const result = decode(wire);
  render(<FactorHomogenizationEvidence result={result} />);
  expect(screen.queryByRole('alert')).toBeNull();
  const memory = screen.getByRole('table', { name: 'Memória por comparável (BRL/m2)' });
  const row = within(memory).getByRole('row', { name: /FA-A.*100/ });
  expect(within(row).getByRole('rowheader', { name: 'FA-A' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '100' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '90' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '1,1' })).toBeVisible();
  expect(within(row).getByRole('cell', { name: '99' })).toBeVisible();
  expect(row).toHaveTextContent('0,2');
  expect(row).toHaveTextContent(result.homogenization.elements[0]!.factors[0]!.sourceRef.hash);
  const comparison = screen.getByRole('table', {
    name: 'Efeito no mesmo conjunto e na mesma base',
  });
  const homogenized = within(comparison).getByRole('row', { name: /Oferta e fatores/ });
  expect(within(homogenized).getByRole('rowheader', { name: 'Oferta e fatores' })).toBeVisible();
  expect(homogenized).toHaveTextContent('111');
  expect(homogenized).toHaveTextContent('189');
  expect(screen.getByText(/Precisão e adoção permanecem indisponíveis/)).toBeVisible();
  expect(screen.getByText(/^ABNT NBR 14653-2:2011 · 2011\.v5 · 9b5744/)).toBeVisible();
  expect(screen.queryByRole('button', { name: /Excluir|Sanear|Adotar/ })).toBeNull();
});

it('identifica a limitação histórica 2.1.0 sem substituir a dispersão publicada', () => {
  render(<FactorHomogenizationEvidence result={decode(historicalZero)} />);
  expect(screen.getByRole('alert')).toHaveTextContent('Resultado histórico 2.1.0');
  const audit = screen.getByRole('table', { name: 'Estado auditado das exclusões' });
  const row = within(audit).getByRole('row', { name: /Originais de todos os registros/ });
  expect(row).toHaveTextContent('FA-A, FA-B, FA-C');
  expect(row).toHaveTextContent('Calculada');
});

it('indisponibilidade mantém o conjunto e as razões sem preço homogeneizado fictício', () => {
  const unavailable = {
    ...wire,
    homogenization: {
      state: 'unavailable',
      reasons: ['Fonte documental pendente: matemática não disponível.'],
      elements: [],
    },
    analysis: {
      ...wire.analysis,
      isolated: [],
      homogenized: {
        ...wire.analysis.homogenized,
        state: 'unavailable',
        reasons: ['Mesmo conjunto não examinável para homogeneização.'],
        mean: null,
        sampleVariance: null,
        sampleStandardDeviation: null,
        coefficientOfVariationPercent: null,
      },
    },
  };
  render(<FactorHomogenizationEvidence result={decode(unavailable)} />);
  expect(screen.getByText('Homogeneização indisponível.')).toBeVisible();
  expect(screen.getByText('Fonte documental pendente: matemática não disponível.')).toBeVisible();
  expect(screen.getByText(/Mesmos comparáveis: FA-A, FA-B, FA-C/)).toBeVisible();
  expect(screen.queryByRole('table', { name: 'Memória por comparável (BRL/m2)' })).toBeNull();
  const row = within(
    screen.getByRole('table', { name: 'Efeito no mesmo conjunto e na mesma base' }),
  ).getByRole('row', { name: /Oferta e fatores/ });
  expect(row).toHaveTextContent('Mesmo conjunto não examinável para homogeneização.');
  expect(within(row).queryByRole('cell', { name: '0' })).toBeNull();
});

const memory = (container: HTMLElement) => {
  const summary = within(container).getByText('Identidade e memória integral');
  fireEvent.click(summary);
  return summary.closest('details')!;
};

it('a memória integral sai em tabelas com rótulos, sem JSON cru', () => {
  const result = decode(wire);
  const { container } = render(<FactorHomogenizationEvidence result={result} />);
  expect(container.querySelector('.runtime-json')).toBeNull();
  const details = memory(container);
  const identity = within(details).getByRole('table', { name: 'Identidade da homogeneização' });
  const value = (label: string) =>
    within(identity).getByRole('rowheader', { name: label }).nextElementSibling;
  expect(value('Motor')).toHaveTextContent('2.1.1');
  expect(value('Contrato da homogeneização')).toHaveTextContent(
    `1.0.1 · ${result.homogenization_contract.sha256}`,
  );
  expect(value('Contrato de fontes')).toHaveTextContent(`1.0.0 · ${result.sources_contract.sha256}`);
  expect(value('Entrada')).toHaveTextContent(result.input_hash);
  expect(value('Avaliando')).toHaveTextContent(result.subject_property_id);
  expect(value('Classificação')).toHaveTextContent('Homogeneização limitada');
  expect(value('Qualificação científica')).toHaveTextContent('Não estabelecida');
  expect(value('Elegibilidade')).toHaveTextContent('Homogeneização: não · Precisão: não · Adoção: não');
  expect(value('Unidades dos atributos')).toHaveTextContent('area: m2; location: index; price: BRL/m2');
  expect(value('Atributos textuais')).toHaveTextContent('typology, region');

  const preparation = within(details).getByRole('table', { name: 'Preparação congelada' });
  const prepared = (label: string) =>
    within(preparation).getByRole('rowheader', { name: label }).nextElementSibling;
  expect(prepared('Data de referência')).toHaveTextContent('2026-10-06');
  expect(prepared('Amostra canônica')).toHaveTextContent(result.preparation.canonicalSampleHash);
  expect(prepared('Contexto')).toHaveTextContent('Tipologia: typology · Região: region');
  expect(prepared('Variável dependente')).toHaveTextContent('price · Preço observado DEMO · BRL/m2');
  expect(prepared('Categoria do preço')).toHaveTextContent(
    'Unitário · base area · moeda BRL · unidade da base m2',
  );
  expect(prepared('Atributos da referência')).toHaveTextContent(
    'area 10 m2; location 1,2 index; region DEMO_Centro; typology DEMO_urban_residential',
  );

  const elements = within(details).getByRole('table', { name: 'Elementos congelados na preparação' });
  for (const header of [
    'Elemento',
    'Situação',
    'Preço observado',
    'Natureza',
    'Coleta',
    'Fonte',
    'Valor da base',
    'Atributos',
    'Oferta atribuída',
    'Fatores atribuídos',
    'Justificativa',
  ])
    expect(within(elements).getByRole('columnheader', { name: header })).toBeInTheDocument();
  const row = within(elements).getByRole('row', { name: /^FA-A/ });
  expect(within(row).getByRole('cell', { name: 'Ativo' })).toBeInTheDocument();
  expect(within(row).getByRole('cell', { name: '100' })).toBeInTheDocument();
  expect(within(row).getByRole('cell', { name: 'Oferta' })).toBeInTheDocument();
  expect(within(row).getByRole('cell', { name: '2026-10-01' })).toBeInTheDocument();
  expect(within(row).getByRole('cell', { name: '10' })).toBeInTheDocument();
  expect(row).toHaveTextContent('area 10 m2; location 1,1 index; price 100 BRL/m2');
  expect(row).toHaveTextContent('0,9 · DEMO: fator de oferta individual');
  expect(row).toHaveTextContent('location 1,2 · fonte bf95387b-e12b-428f-b5c2-5264de6f4901 v1');
  expect(row).toHaveTextContent('Sem justificativa registrada');

  const sources = within(details).getByRole('table', { name: 'Versões de fonte congeladas' });
  const source = within(sources).getAllByRole('row')[1]!;
  const version = result.preparation.sourceVersions[0]!;
  expect(source).toHaveTextContent(version.sourceId);
  expect(source).toHaveTextContent(version.document.title);
  expect(source).toHaveTextContent('Documentada');
  expect(source).toHaveTextContent(version.hash);
  expect(source).toHaveTextContent(version.recordedAt);

  for (const header of container.querySelectorAll('th'))
    expect(header.getAttribute('scope'), header.textContent ?? '').toMatch(/^(col|row)$/);
});

it('campo da preparação ausente mostra o motivo, nunca zero ou branco', () => {
  const missing = structuredClone(wire);
  Object.assign(missing.preparation.elements[0]!, {
    observedValue: null,
    baseValue: null,
    collectedAt: null,
    dataNature: null,
    assignment: null,
  });
  const { container } = render(<FactorHomogenizationEvidence result={decode(missing)} />);
  const elements = within(memory(container)).getByRole('table', {
    name: 'Elementos congelados na preparação',
  });
  const row = within(elements).getByRole('row', { name: /^FA-A/ });
  expect(
    within(row).getAllByRole('cell', { name: 'Não registrado na amostra auditada' }),
  ).toHaveLength(4);
  expect(
    within(row).getByRole('cell', { name: 'Sem atribuição registrada na preparação' }),
  ).toBeInTheDocument();
  expect(within(row).queryByRole('cell', { name: '0' })).toBeNull();
});
