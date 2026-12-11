import {useState} from 'react';
import {render,screen,fireEvent,within} from '@testing-library/react';
import {describe,it,expect} from '#test';
import type {RuntimeDocument} from '@aimob/contracts';
import {DossierEditor} from './DossierEditor';
import {newDocument} from './document';

function Editor({editable=true}:{editable?:boolean}) {
  const first=newDocument();
  first.subjects.push({id:'7b80ef69-f8d5-4de0-9aa6-8b282c899414',designation:'Outro imóvel',values:{}});
  const [document,setDocument]=useState<RuntimeDocument>(first);
  return <DossierEditor document={document} revision={1} editable={editable} savedEvidenceIds={[]} onChange={(patch,remove)=>setDocument(previous=>{const next={...previous,...patch};if(remove)delete next[remove];return next;})}
    onUpload={()=>Promise.reject(new Error('Upload pertence ao teste HTTP.'))} onDownload={()=>Promise.resolve()} />;
}
describe('Dossiê na interface ativa',()=>{
  it('mantém caracterização e situação de vistoria independentes por avaliando',()=>{
    render(<Editor />);
    const first=within(screen.getByRole('group',{name:'Imóvel avaliando · caracterização e vistoria'}));
    const second=within(screen.getByRole('group',{name:'Outro imóvel · caracterização e vistoria'}));
    fireEvent.change(first.getByLabelText('Endereço'),{target:{value:'Endereço do primeiro'}});
    expect(first.getByLabelText('Endereço')).toHaveValue('Endereço do primeiro');
    expect(second.getByLabelText('Endereço')).toHaveValue('');
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'performed'}});
    expect(first.getByLabelText('Data efetiva da vistoria')).toBeInTheDocument();
    expect(second.getByLabelText('Situação da vistoria')).toHaveValue('');
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'not_performed'}});
    expect(first.queryByLabelText('Data efetiva da vistoria')).not.toBeInTheDocument();
    expect(second.getByText('Pendência: vistoria não registrada.')).toBeInTheDocument();
  });
  it('exige aplicabilidade explícita do diagnóstico e permite retirar conteúdo sem fabricar declaração',()=>{
    render(<Editor />);
    const diagnosis=within(screen.getByRole('group',{name:'Diagnóstico de mercado profissional'}));
    fireEvent.change(diagnosis.getByLabelText('Diagnóstico de mercado profissional'),{target:{value:'Análise profissional redigida.'}});
    expect(diagnosis.getAllByRole('checkbox').every(input=>!(input instanceof HTMLInputElement)||!input.checked)).toBe(true);
    fireEvent.click(diagnosis.getByLabelText('Imóvel avaliando'));
    expect(diagnosis.getByLabelText('Imóvel avaliando')).toBeChecked();
    expect(diagnosis.getByLabelText('Outro imóvel')).not.toBeChecked();
    fireEvent.change(diagnosis.getByLabelText('Diagnóstico de mercado profissional'),{target:{value:''}});
    expect(diagnosis.getByText('Pendência: conteúdo não informado.')).toBeInTheDocument();
  });
  it('apresenta pendências e impede edição pelo revisor',()=>{
    render(<Editor editable={false} />);
    expect(screen.getByLabelText('Nome do solicitante')).toBeDisabled();
    expect(screen.getByText('Pendência: solicitante não informado.')).toBeInTheDocument();
    expect(screen.getAllByLabelText('Situação da vistoria').every(input=>input instanceof HTMLSelectElement&&input.disabled)).toBe(true);
    expect(screen.getByRole('button',{name:'Preparar vínculo da evidência'})).toBeDisabled();
  });
  it('alternar a situação da vistoria não aproveita motivo nem limitação como achados da visita',()=>{
    render(<Editor />);
    const first=within(screen.getByRole('group',{name:'Imóvel avaliando · caracterização e vistoria'}));
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'not_performed'}});
    fireEvent.change(first.getByLabelText('Responsável pelo registro da vistoria'),{target:{value:'Ana Mendes'}});
    fireEvent.change(first.getByLabelText('Motivo ou observações da vistoria'),{target:{value:'Proprietário não autorizou o acesso.'}});
    fireEvent.change(first.getByLabelText('Limitações da vistoria'),{target:{value:'Caracterização apenas documental.'}});
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'performed'}});
    expect(first.getByLabelText('Motivo ou observações da vistoria')).toHaveValue('');
    expect(first.getByLabelText('Limitações da vistoria')).toHaveValue('');
    expect(first.getByLabelText('Data efetiva da vistoria')).toHaveValue('');
    expect(first.getByLabelText('Responsável pelo registro da vistoria')).toHaveValue('Ana Mendes');
    fireEvent.change(first.getByLabelText('Limitações da vistoria'),{target:{value:'Sem acesso à cobertura.'}});
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'not_performed'}});
    expect(first.getByLabelText('Limitações da vistoria')).toHaveValue('');
  });
  it('registra vistoria parcial com formas de acesso e vistoriador distinto do responsável técnico',()=>{
    render(<Editor />);
    const first=within(screen.getByRole('group',{name:'Imóvel avaliando · caracterização e vistoria'}));
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'performed'}});
    expect(first.getByLabelText('Escopo da vistoria')).toHaveValue('full');
    expect(first.queryByLabelText('Justificativa da falta de acesso interno')).not.toBeInTheDocument();
    fireEvent.change(first.getByLabelText('Escopo da vistoria'),{target:{value:'partial'}});
    expect(first.getByText('Vistoria parcial exige ao menos uma forma de acesso.')).toBeInTheDocument();
    fireEvent.click(first.getByLabelText('Áreas comuns'));
    expect(first.getByLabelText('Áreas comuns')).toBeChecked();
    expect(first.queryByText('Vistoria parcial exige ao menos uma forma de acesso.')).not.toBeInTheDocument();
    expect(first.getByLabelText('Justificativa da falta de acesso interno')).toBeInTheDocument();
    expect(first.getByLabelText('Fontes alternativas usadas')).toBeInTheDocument();
    expect(first.getByLabelText('Vistoria feita pelo responsável técnico do laudo')).toBeChecked();
    expect(first.queryByLabelText('Nome de quem vistoriou')).not.toBeInTheDocument();
    fireEvent.click(first.getByLabelText('Vistoria feita pelo responsável técnico do laudo'));
    fireEvent.change(first.getByLabelText('Nome de quem vistoriou'),{target:{value:'Bruno Lima'}});
    expect(first.getByLabelText('Nome de quem vistoriou')).toHaveValue('Bruno Lima');
  });
  it('declara situação paradigma com acordo e sinaliza as pendências',()=>{
    render(<Editor />);
    const first=within(screen.getByRole('group',{name:'Imóvel avaliando · caracterização e vistoria'}));
    fireEvent.change(first.getByLabelText('Situação da vistoria'),{target:{value:'not_performed'}});
    expect(first.getByText('Pendência: vistoria não realizada sem situação paradigma declarada.')).toBeInTheDocument();
    fireEvent.click(first.getByLabelText('Declarar situação paradigma para este avaliando'));
    expect(first.queryByText('Pendência: vistoria não realizada sem situação paradigma declarada.')).not.toBeInTheDocument();
    expect(first.getByText('Pendência: acordo da situação paradigma não registrado.')).toBeInTheDocument();
    fireEvent.change(first.getByLabelText('Tipo da situação paradigma'),{target:{value:'virtual'}});
    expect(first.getByLabelText('Tipo da situação paradigma')).toHaveValue('virtual');
    fireEvent.change(first.getByLabelText('Parte contratante do acordo'),{target:{value:'Banco S.A.'}});
    expect(first.queryByText('Pendência: acordo da situação paradigma não registrado.')).not.toBeInTheDocument();
    fireEvent.change(first.getByLabelText('Parte contratante do acordo'),{target:{value:''}});
    expect(first.getByText('Pendência: acordo da situação paradigma não registrado.')).toBeInTheDocument();
  });
  it('aceita texto ou "não se aplica" com motivo em cada seção do roteiro',()=>{
    render(<Editor />);
    const first=within(screen.getByRole('group',{name:'Imóvel avaliando · caracterização e vistoria'}));
    expect(first.getByText('Pendência: caracterização incompleta: região.')).toBeInTheDocument();
    fireEvent.change(first.getByLabelText('Região'),{target:{value:'Bairro residencial consolidado.'}});
    expect(first.queryByText('Pendência: caracterização incompleta: região.')).not.toBeInTheDocument();
    fireEvent.click(first.getByLabelText('Não se aplica: Legislação e restrições'));
    expect(first.getByText('Pendência: caracterização incompleta: legislação e restrições.')).toBeInTheDocument();
    fireEvent.change(first.getByLabelText('Motivo de não se aplicar: Legislação e restrições'),{target:{value:'Sem restrição além do zoneamento.'}});
    expect(first.queryByText('Pendência: caracterização incompleta: legislação e restrições.')).not.toBeInTheDocument();
  });
});
