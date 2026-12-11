# Política de segurança

## Como relatar uma vulnerabilidade

Não abra issue pública. Use o relato privado do GitHub: aba **Security** do repositório → **Report a vulnerability**.

Inclua a versão afetada, os passos para reproduzir e o impacto que você observou. A resposta inicial sai em até 7 dias. Corrigido o problema, o relato é publicado como advisory, com crédito a quem relatou, se a pessoa quiser.

## Versões suportadas

Só a versão mais recente publicada recebe correções de segurança.

## Escopo

Interessam em especial:

- a integridade das execuções seladas e do encadeamento de hashes;
- o backup e a restauração do banco local;
- o canal de atualização do aplicativo e a verificação de assinatura dos pacotes;
- a fronteira IPC entre a interface web e o núcleo Rust.
