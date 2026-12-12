# ADR 0026: varredura periódica das credenciais que sustentam pacote publicado

- Status: Accepted; suspensa pela [ADR 0042](0042-arquitetura-offline-tauri-sqlite.md)
- Data: 2026-08-28
- Escopo: AIMOB Urbano, módulos `ProfessionalIdentity` e `ConclusionPipeline`, reconsulta autônoma ao conselho de classe

## Contexto

A [#316](https://github.com/ale-arc/aimob-privado/issues/316) fez com que um pacote documental já publicado relatasse o desamparo quando a credencial de responsabilidade técnica (ART/RRT) que o sustentava deixasse de valer. No entanto, o gatilho da reavaliação continuou dependendo da verificação manual — um gesto humano. Uma anuidade que vence no mundo real não alterava nada no sistema até que alguém, por iniciativa própria, mandasse verificar novamente aquela pessoa. O caso paradigmático — a credencial que expira — não era detectado pela plataforma de forma autônoma.

A [#331](https://github.com/ale-arc/aimob-privado/issues/331) ([ADR 0015](0015-a-consulta-ao-conselho-e-ato-da-plataforma.md)) estabeleceu que a consulta ao conselho é ato da plataforma atrás de `ProfessionalRegistryPort`, e não um veredito informado pelo chamador. Com essa porta consolidada, tornou-se viável a reconsulta autônoma e periódica.

A decisão foi tomada na issue [A plataforma reconsulta as credenciais que sustentam pacote publicado](https://github.com/ale-arc/aimob-privado/issues/333).

## Decisão

1. **O dono do ato é a plataforma com ator declarado (`system:credential-sweep`).**
   Numa varredura periódica não há usuário humano interagindo com a interface. Atribuir o ato a qualquer pessoa da organização falsearia a auditoria, afirmando que ela realizou uma verificação que não praticou. A plataforma assume a autoria declarada com o identificador estável `system:credential-sweep`. Tanto a verificação do conselho (`professional_identity.verified_api` / `professional_identity.registry_unavailable`) quanto os eventos de sustentação do pacote (`published_manifest_bundle.support_lapsed` / `published_manifest_bundle.support_restored`) registram este ator.

2. **O alcance é restrito às credenciais que sustentam pacote publicado.**
   Consultar conselhos de classe é uma operação sobre recurso externo com limites de requisição e custo de rede. Reconsultar todas as credenciais cadastradas na organização desperdiçaria recursos com cadastros que não possuem exposição jurídica vigente — e que, quando forem utilizados, serão validados no portão síncrono da publicação ou assinatura. A varredura alcança exclusivamente os profissionais vinculados a ARTs/RRTs de pacotes documentais já publicados (`PublishedManifestBundle`). No ciclo de varredura, consultas para a mesma credencial/registro são deduplicadas para evitar chamadas redundantes.

3. **A cadência é configurável por ambiente.**
   A varredura pode ser executada sob demanda por serviço (`ProfessionalRegistrySweepService.sweepOrganization` / `sweepAll`) e é agendada periodicamente em background via variáveis de ambiente (`PROFESSIONAL_REGISTRY_SWEEP_ENABLED`, `PROFESSIONAL_REGISTRY_SWEEP_INTERVAL_MS`), sendo interrompida de forma limpa no encerramento da aplicação (`OnApplicationShutdown`).

4. **A indisponibilidade do conselho é observável e não corrompe estado.**
   Seguindo a ADR 0015 §4, a falha de comunicação com o conselho (`ProfessionalRegistryUnavailableError`) não é interpretada como credencial reprovada nem altera a credencial salva. A tentativa sem resposta é registrada na trilha imutável de auditoria (`professional_identity.registry_unavailable` com ator `system:credential-sweep`) e computada no sumário da varredura, garantindo que o erro seja observável sem gerar falso relato de desamparo.

5. **Reuso estrito do fluxo construído pela #316 e #331 (Zero duplicação de regras).**
   A varredura dispara `verifyWithApi` sob o contexto de sistema, notificando o observador `PROFESSIONAL_CREDENTIAL_OBSERVER` (`onProfessionalCredentialChanged`), que por sua vez reavalia a sustentação dos pacotes por meio de `assessPublishedBundleSupport` e `isProfessionalApproved`. Não existe segundo formato de evento, nem regra paralela de veredito.

## Consequências

- Uma credencial que caduca no conselho passa a gerar relato de desamparo (`published_manifest_bundle.support_lapsed`) automaticamente na próxima varredura, sem intervenção humana.
- A trilha de auditoria distingue claramente verificações solicitadas por usuários daquelas realizadas pela plataforma autônoma (`actorId: 'system:credential-sweep'`).
- Organizações sem pacotes publicados não consomem quota de consulta ao conselho durante a varredura.
- A indisponibilidade de rede ou do conselho durante a madrugada/background não silencia erros e não invalida credenciais vigentes.
