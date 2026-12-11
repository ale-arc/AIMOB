// Contrato de comportamento do AimobClient (#809) contra o núcleo real do aplicativo empacotado.
//
// Os mesmos casos rodam em `bun run test` contra o MemoryAimobClient. Aqui o TauriClient da
// interface recebe um invocador que passa pela ponte IPC da WebView: o erro do núcleo chega como
// o objeto que o comando rejeitou, então o código (`conflict`, `not_found`) é o que a interface vê.

import { aimobClientContractCases } from '../../apps/web/src/client/contract/cases.ts';
import { TauriClient } from '../../apps/web/src/client/tauri-client.ts';

/** Invocador do TauriClient sobre a ponte IPC da WebView dirigida pelo WebDriver. */
function webViewInvoker(session) {
  return async (command, args = {}) => {
    const outcome = await session.executeAsync(
      `const [command, args, done] = arguments;
       window.__TAURI_INTERNALS__.invoke(command, args).then(
         value => done({ ok: true, value }),
         error => done({ ok: false, error }),
       );`,
      [command, args],
    );
    if (!outcome) throw new Error(`IPC ${command} sem resposta`);
    if (!outcome.ok) throw outcome.error;
    return outcome.value;
  };
}

/** Roda cada caso do contrato contra o núcleo; os casos apagam as avaliações que criam. */
export async function runClientContract(session, log) {
  const client = new TauriClient(webViewInvoker(session));
  for (const contractCase of aimobClientContractCases) {
    log(`  · ${contractCase.name}`);
    await contractCase.run(client);
  }
}
