import { useLayoutEffect, type ReactNode } from 'react';
import {
  PanelDraftContext,
  usePanelDraftRegistry,
  type PanelDrafts,
} from '../runtime/panel-drafts';

/**
 * Registro de rascunhos de painel para testes: o mesmo provedor que a bancada usa, com acesso
 * ao conteúdo registrado. Desmontar e remontar o painel sob o mesmo registro reproduz a volta
 * a um rascunho preservado.
 */
export function panelRegistryProbe() {
  const probe: { drafts: PanelDrafts } = { drafts: {} };
  function Registry({ children }: { children?: ReactNode }) {
    const registry = usePanelDraftRegistry();
    useLayoutEffect(() => {
      probe.drafts = registry.drafts;
    });
    return <PanelDraftContext.Provider value={registry}>{children}</PanelDraftContext.Provider>;
  }
  return { Registry, drafts: () => probe.drafts };
}
