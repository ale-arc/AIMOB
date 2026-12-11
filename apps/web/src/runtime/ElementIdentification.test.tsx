import {render,screen,fireEvent} from '@testing-library/react';
import {it,expect,vi} from '#test';
import type {RuntimeDocument} from '@aimob/contracts';
import {ElementIdentification} from './ElementIdentification';

const photo={id:'0b9f8f61-3c55-4d43-9a6c-5f7c0b7d7e01',appraisalId:'0b9f8f61-3c55-4d43-9a6c-5f7c0b7d7e02',subjectIds:[],createdRevision:1,originalName:'fachada.png',origin:'Vistoria',recordedAt:'2026-12-01',artifact:{mediaType:'image/png'}};
const pdf={...photo,id:'0b9f8f61-3c55-4d43-9a6c-5f7c0b7d7e03',originalName:'matricula.pdf',artifact:{mediaType:'application/pdf'}};
const files=[photo,pdf] as unknown as NonNullable<RuntimeDocument['evidence']>;

it('registra endereço, observação local e fotos no elemento e remove campos vazios',()=>{
  const change=vi.fn();
  const row={id:'E-1',values:{},excluded:false,justification:'',source:'Imobiliária'};
  const {rerender}=render(<ElementIdentification row={row} evidenceFiles={files} disabled={false} onChange={change} />);
  expect(screen.queryByLabelText(/matricula\.pdf/)).toBeNull();
  fireEvent.change(screen.getByLabelText('Endereço do elemento E-1'),{target:{value:'Rua A, 10'}});
  expect(change).toHaveBeenLastCalledWith({...row,address:'Rua A, 10'});
  fireEvent.click(screen.getByLabelText(/Características observadas no local/));
  expect(change).toHaveBeenLastCalledWith({...row,observedLocally:true});
  fireEvent.click(screen.getByLabelText(/fachada\.png/));
  expect(change).toHaveBeenLastCalledWith({...row,photoEvidenceIds:[photo.id]});
  rerender(<ElementIdentification row={{...row,photoEvidenceIds:[photo.id]}} evidenceFiles={files} disabled={false} onChange={change} />);
  fireEvent.click(screen.getByLabelText(/fachada\.png/));
  expect(change).toHaveBeenLastCalledWith(row);
});
