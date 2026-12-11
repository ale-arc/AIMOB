# Pesquisa: viabilidade das candidatas de distribuição e documento

- Data: 2026-12-11.
- Ticket: [#6](https://github.com/ale-arc/AIMOB/issues/6), filho do mapa [#4](https://github.com/ale-arc/AIMOB/issues/4).
- Base inspecionada: `origin/main` em `2e3ffb18`.
- Escopo: o custo e as exigências de cada candidata. Nada de código, configuração ou ADR foi alterado. Os preços são de tabela pública e podem mudar.

## Resumo

| # | Candidata | Esforço | Principal bloqueador |
|---|---|---|---|
| 1 | Auto-updater do Tauri v2 | **P** (só falta publicar o canal) | Nenhum custo. O risco é operacional: a chave privada do updater precisa de cópia de segurança, porque sem ela não sai mais atualização para quem já instalou. |
| 2 | Instalador assinado no Windows | **P** no código (já pronto), mas há um bloqueio externo | Custo recorrente. O Azure Artifact Signing (US$ 9,99/mês) não emite certificado público para ninguém no Brasil, então sobra um certificado OV de AC comercial: em torno de US$ 150–300/ano, chave obrigatoriamente em hardware (token ou HSM em nuvem) e validade máxima de 460 dias. EV não traz mais vantagem no SmartScreen. |
| 3 | PDF/A-2b local | **M** | Nenhum de licença. O Word só gera PDF/A-1 pela automação; o LibreOffice gera PDF/A-2b, mas não está em toda máquina; a validação (veraPDF) pede Java instalado. Embutir qualquer dessas ferramentas contraria a [ADR 0044](../adr/0044-pdf-do-laudo-por-conversor-local.md). |
| 4 | Assinatura ICP-Brasil (PAdES) | **G** | Não existe biblioteca Rust madura que produza PAdES nas políticas da ICP-Brasil. AD-RT exige carimbo do tempo de ACT credenciada (serviço pago e online), e o avaliador precisa ter certificado A1 ou A3. |

## 1. Auto-updater do Tauri v2

### O que já existe

O updater está implementado (#745 do `aimob-privado`):

- `apps/desktop/src-tauri/src/updates.rs` lê o canal (`AIMOB_UPDATER_PUBKEY` e `AIMOB_UPDATER_ENDPOINT`) do ambiente do build de release. Um build sem as duas variáveis nunca consulta atualização. A preferência de checar ao abrir é guardada por máquina, e há backup automático antes de instalar (`aimob-pre-update-*.zip`).
- `apps/desktop/src-tauri/src/commands/updates.rs` consulta com tempo-limite, baixa o pacote, confere a assinatura e descarta o pacote que não confere.
- `scripts/release/windows.mjs` liga `createUpdaterArtifacts`, injeta a `pubkey` e grava o `latest.json` estático em `target/release-windows/<versão>/`.
- Em `tauri.conf.json`, `plugins.updater.pubkey` fica vazio de propósito: a chave entra pelo override do release.
- A coluna "Limite" de `docs/IMPLEMENTATION_STATUS.md` está desatualizada sobre isso (apontado no inventário #5).

### O que falta

1. Gerar o par de chaves com `tauri signer generate` e guardar a privada fora do repositório, com cópia de segurança. A documentação do Tauri avisa que a assinatura do updater "cannot be disabled" e que perder a chave privada impede publicar atualizações para quem já instalou ([Tauri, Updater](https://v2.tauri.app/plugin/updater/)).
2. Escolher a hospedagem. O GitHub Releases do próprio repositório serve: o repositório é público, ainda não tem nenhuma release (`gh api repos/ale-arc/AIMOB/releases` → 0), e a documentação do Tauri usa `https://github.com/<dono>/<repo>/releases/latest/download/latest.json` como exemplo de endpoint estático ([Tauri, Updater](https://v2.tauri.app/plugin/updater/)). A Microsoft também cita o GitHub Releases como opção gratuita de hospedagem para download direto ([Microsoft, Publish your first Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app)). Assim:
   - `AIMOB_UPDATER_ENDPOINT=https://github.com/ale-arc/AIMOB/releases/latest/download/latest.json`;
   - `AIMOB_RELEASE_BASE_URL=https://github.com/ale-arc/AIMOB/releases/download/v<versão>`.
3. Subir o instalador e o `latest.json` de cada versão (`gh release create v<versão> <instalador> latest.json`). Hoje o script gera os arquivos e para aí. Acrescentar o upload é opcional e pequeno, e roda sem GitHub Actions.

### Formato do manifesto

Os campos obrigatórios são `version` (SemVer), `platforms.<os>-<arch>.url` e `platforms.<os>-<arch>.signature`; `notes` e `pub_date` (RFC 3339) são opcionais. `signature` leva o conteúdo do `.sig`, não um caminho. O Tauri valida o arquivo inteiro antes de comparar versões, então toda plataforma listada precisa estar completa. No Windows, o v2 reaproveita o próprio instalador NSIS como artefato de atualização. O `installMode` padrão é `passive` ([Tauri, Updater](https://v2.tauri.app/plugin/updater/)). O `buildManifest` de `windows.mjs` já segue esse formato, com a chave `windows-x86_64`.

### Máquina offline

A documentação do Tauri só diz que um endpoint com resposta fora de 2xx faz o plugin tentar o próximo e que o TLS é exigido em produção. O comportamento offline está no código do AIMOB: um erro de rede cai na categoria `network`, a consulta volta como `Unavailable` e o aplicativo segue normalmente. Nada fica bloqueado. A máquina que nunca se conecta só se atualiza com o avaliador baixando o instalador novo e rodando à mão por cima.

### Esforço e bloqueadores

- **P.** Gerar a chave, definir três variáveis, publicar a primeira release e, se quiser, automatizar o upload.
- Sem custo nem conta paga. O único risco é a custódia da chave privada.
- Ressalva: o updater é independente do certificado Authenticode, mas o primeiro instalador ainda chega pelo navegador, e é lá que o SmartScreen atua (ver candidata 2).

## 2. Instalador assinado no Windows

### O que já existe

`scripts/release/windows.mjs` assina tudo pelo `bundle.windows.signCommand` do Tauri: o executável, os plugins e o desinstalador do NSIS, e o próprio instalador. O certificado vem do repositório do Windows (`AIMOB_SIGN_CERT_THUMBPRINT`) ou de um `.pfx` (`AIMOB_SIGN_PFX`). A assinatura leva carimbo RFC 3161 (por padrão o da DigiCert) e é conferida com `signtool verify /pa` logo em seguida. Sem certificado, o script recusa gerar o release, a menos que receba `--unsigned`. Do lado do código não falta nada. Falta o certificado.

### Tipos de certificado

| Opção | Custo | Quem pode obter | Efeito no SmartScreen | Integração com o script atual |
|---|---|---|---|---|
| **Azure Artifact Signing** (antigo Trusted Signing) | Basic a US$ 9,99/mês com 5.000 assinaturas; Premium a US$ 99,99/mês; excedente a US$ 0,005 por assinatura ([Azure Retail Prices API](https://prices.azure.com/api/retail/prices?$filter=serviceName%20eq%20'Trusted%20Signing')). Cobrança cheia desde a criação da conta, sem pro rata, e só em assinatura Azure paga ([FAQ](https://learn.microsoft.com/en-us/azure/artifact-signing/faq)). | Certificado *Public Trust* só para organizações nos EUA, Canadá, UE, Reino Unido, Austrália, Nova Zelândia, Japão, Coreia do Sul, Singapura, Suíça, Noruega e Israel. Pessoa física só nos EUA e no Canadá ([Quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)). **O Brasil não está na lista.** A região Azure "Brazil South" existe, mas a restrição é de quem passa pela validação de identidade, não de onde o serviço roda. | Reputação acumula com o tempo, como em qualquer certificado. | Por `signCommand` com `artifact-signing-cli` ([Tauri, Windows code signing](https://v2.tauri.app/distribute/sign/windows/)). Exigiria um terceiro modo no script. |
| **OV de AC comercial** (DigiCert, Sectigo etc.) | Em torno de US$ 150–300/ano, pela própria Microsoft ([Publish your first Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app)). Somam-se o token ou o serviço de HSM em nuvem da AC. | Pessoa física ou jurídica, conforme a AC. É a opção que a Microsoft indica para quem não é elegível ao Artifact Signing. | Avisa como "app não reconhecido", mas mostra o editor verificado, até acumular reputação. | Pronto: um token físico com minidriver expõe o certificado no repositório do Windows, e basta o thumbprint. Um HSM em nuvem da AC pede um `signCommand` próprio (ajuste pequeno). |
| **EV** | Mais caro que o OV. | Só pessoa jurídica. | **Nenhuma vantagem.** A Microsoft diz que o EV não contorna mais o SmartScreen e que pagar a mais por isso "is no longer justified" ([SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)). O Tauri registra o mesmo desde 2024 ([Tauri](https://v2.tauri.app/distribute/sign/windows/)). | Igual ao OV. |

### Regras do CA/Browser Forum para qualquer certificado público

- Desde 2023-06-01, a chave do assinante precisa ser "generated, stored, and used in a suitable Hardware Crypto Module" (§6.2.7.4.2). Na prática, token físico ou HSM em nuvem. O `.pfx` exportável deixou de existir para certificados novos ([CA/B Forum, Code Signing BR](https://cabforum.org/working-groups/code-signing/requirements/)). O modo `AIMOB_SIGN_PFX` do script só serve para teste com certificado próprio.
- Certificados emitidos a partir de 2026-03-01 valem no máximo 460 dias (§6.3.2, [Ballot CSC-31](https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction)). Ou seja, renovação anual, com nova validação.

### SmartScreen

Ele avalia a reputação do editor (o certificado) e a do arquivo (o hash). Um binário novo e assinado ainda pode ser avisado até acumular reputação, o que leva "several weeks and hundreds of clean installs". Sem assinatura, a reputação recomeça do zero a cada versão. Com a mesma identidade de assinatura, a reputação do certificado passa para as versões novas. Certificado autoassinado vale o mesmo que nenhum. No Windows 11, o Smart App Control bloqueia não assinados sem reputação ([SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)).

### Microsoft Store como rota alternativa

O cadastro de desenvolvedor é gratuito, mas o Tauri só gera EXE/MSI, não MSIX ([Tauri, Microsoft Store](https://v2.tauri.app/distribute/microsoft-store/)). Um instalador Win32 submetido à Store precisa estar assinado com certificado de AC do Microsoft Trusted Root Program, e autoassinado é recusado ([Publish your first Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app)). A Store não dispensa o certificado do AIMOB.

### Esforço e bloqueadores

- **P** no repositório: o código está pronto, e só um HSM em nuvem pediria um `signCommand` novo.
- **Bloqueador externo:** custo recorrente de um OV (cerca de US$ 150–300/ano mais o token), validação de identidade na AC e renovação anual. O Artifact Signing, mais barato, está fechado para o Brasil hoje.

## 3. PDF/A-2b local

### O que já existe

A [ADR 0044](../adr/0044-pdf-do-laudo-por-conversor-local.md) gera o PDF a partir do DOCX com um conversor já instalado (Word por COM ou LibreOffice `soffice`) e nunca embute nem baixa conversor. Diz também que PDF/A e veraPDF "continuam fora".

### Geração

| Ferramenta | PDF/A possível | Como | Licença | Tamanho |
|---|---|---|---|---|
| **LibreOffice** (adaptador existente) | PDF/A-1b, **2b** e 3b | `--convert-to 'pdf:writer_pdf_Export:{"SelectPdfVersion":{"type":"long","value":"2"}}'`; o valor 2 corresponde a PDF/A-2b ([LibreOffice Help, PDF export params](https://help.libreoffice.org/latest/en-US/text/shared/guide/pdf_params.html)) | MPL-2.0 ([LibreOffice, licenças](https://www.libreoffice.org/about-us/licenses/)) | MSI de 376 MB (26.8.3, Win x86-64, `Content-Length` medido no espelho oficial) |
| **Microsoft Word** (adaptador existente) | **Só PDF/A-1** | `ExportAsFixedFormat(..., UseISO19005_1:=True)`; o parâmetro só limita a "ISO 19005-1" e não há opção para a parte 2 ([Word VBA](https://learn.microsoft.com/en-us/office/vba/api/word.document.exportasfixedformat)) | Proprietário, já instalado pelo usuário | — |
| **Ghostscript** (pós-processamento de qualquer PDF) | PDF/A-1b, 2b e 3b ("only supports ... versions 1-3 and conformance level b") | `-dPDFA=2 -sColorConversionStrategy=RGB -dPDFACompatibilityPolicy=1`, com `PDFA_def.ps` e perfil ICC. Com a política padrão (0), o arquivo sai **não** conforme; só a política 1 garante conformidade, descartando recursos ([Ghostscript, pdfwrite](https://ghostscript.readthedocs.io/en/latest/VectorDevices.html)) | AGPL-3.0 ou comercial ([Artifex](https://artifex.com/licensing), [downloads](https://www.ghostscript.com/releases/gsdnld.html)) | `gs10081w64.exe` com 65 MB (release de 2026-12-09) |

### Validação

**veraPDF**, a referência aberta: `verapdf --flavour 2b arquivo.pdf`. O código de saída 0 significa conforme e 1 significa reprovado; há saída em JSON ([veraPDF CLI](https://docs.verapdf.org/cli/validation/)). A licença é dupla, GPLv3+ ou MPLv2+, e ele roda em Java 8 a 25 ([veraPDF-library](https://github.com/veraPDF/veraPDF-library)). O instalador `verapdf-installer.zip` tem 33 MB, sem contar o Java, que o usuário teria de instalar.

Em Rust, o `oxidize-pdf` (MIT) anuncia validação PDF/A em 8 níveis, mas não se compara ao veraPDF e não gera PDF/A ([oxidizePdf](https://github.com/bzsanti/oxidizePdf)). Não verifiquei essa alegação, e por isso não serve como prova de conformidade.

### Licenças diante da AGPL-3.0

Nenhuma é incompatível:

- MPL-2.0 (LibreOffice e uma das opções do veraPDF) admite combinação com as licenças GNU.
- A GPLv3 (outra opção do veraPDF) combina com a AGPLv3 pela cláusula 13 de ambas.
- O Ghostscript AGPL é a mesma licença do AIMOB.

Rodar qualquer uma como processo externo já instalado, como faz a ADR 0044, nem cria obra combinada. A questão real não é licença: é que embutir 65–376 MB e um runtime Java contraria a ADR 0044 e pede ADR nova.

### Caminho viável

1. No adaptador LibreOffice, passar `SelectPdfVersion=2`. O resultado é PDF/A-2b nativo.
2. No adaptador Word, passar `UseISO19005_1=True`. O resultado é PDF/A-1b, que também é formato de arquivamento, mas não o 2b pedido.
3. Validar com o veraPDF quando ele estiver instalado. A detecção segue o padrão da ADR 0044 (registro, sistema de arquivos e versão). Sem veraPDF, o PDF fica rotulado "PDF/A declarado pelo conversor, não validado".
4. Registrar em `report_pdfs` a parte e o nível PDF/A declarados e o resultado da validação. Isso pede migração nova (conferir o próximo número livre em `MIGRATIONS` contra `origin/main`).

### Esforço e bloqueadores

- **M.** Opção de filtro em dois adaptadores, um terceiro adaptador para o validador, uma migração, a interface do rótulo e uma ADR que emende a 0044.
- Nenhum bloqueio de licença nem de custo.
- Limites práticos: só quem tem LibreOffice obtém PDF/A-2b; quem só tem Word fica no PDF/A-1b; e a validação pede Java e veraPDF instalados.

## 4. Assinatura digital ICP-Brasil do laudo (PAdES)

### Exigências normativas

- **Base legal:** declarações em documento eletrônico assinado com certificado ICP-Brasil "presumem-se verdadeiros em relação aos signatários" (MP 2.200-2/2001, art. 10, §1º, [Planalto](https://www.planalto.gov.br/ccivil_03/mpv/antigas_2001/2200-2.htm)). O §2º admite outros meios, desde que aceitos pelas partes.
- **Norma técnica:** o DOC-ICP-15.03, *Requisitos das Políticas de Assinatura Digital na ICP-Brasil*, está na **versão 9.0**, aprovada pela IN ITI nº 33/2025 ([IN 33/2025](https://repositorio.iti.gov.br/instrucoes-normativas/IN2025_33_DOC_ICP_15.03.htm)). As políticas PAdES vigentes, com período de assinatura de 12/06/2025 a 22/10/2037, são:
  - AD-RB v1.2 (OID `2.16.76.1.7.1.11.1.2`);
  - AD-RT v1.2 (`2.16.76.1.7.1.12.1.2`);
  - AD-RC v1.3 (`2.16.76.1.7.1.13.1.3`);
  - AD-RA v1.3 (`2.16.76.1.7.1.14.1.3`).

  A v1.3 aceita RSA (2048 bits), ECDSA (256) e Ed25519/Ed448, e a raiz ICP-Brasil v12 entra nos caminhos de certificação.
- **Perfil:** segundo o texto consolidado do DOC-ICP-15.03 ([IN 03/2021 compilada](https://www.gov.br/iti/pt-br/assuntos/legislacao/documentos-principais/IN2021_03_DOCICP15.03_compilada.pdf)), as restrições PAdES seguem os perfis ETSI PAdES-EPES e PAdES-LTV (TS 102 778-3/4, Nota 7). O `SignaturePolicyIdentifier`, com o OID da política, é atributo assinado obrigatório. O único atributo não assinado permitido é o `id-aa-signatureTimeStampToken` (Nota 11), e o restante das informações de validação vai no dicionário DSS/VRI do PDF.
- **Carimbo do tempo:** na tabela A.15 o carimbo aparece como permitido (P) em AD-RB e obrigatório (O) em AD-RT, AD-RC e AD-RA. Ressalva: o próprio documento marca essa tabela como "descontinuada pela IN 08/2018". O nome da política AD-RT ("Referência de Tempo") mantém o carimbo como o seu traço distintivo, mas a regra deve ser conferida nas tabelas A.16 a A.21 antes de implementar.
- **Quem emite o carimbo:** as Autoridades de Carimbo do Tempo credenciadas pelo ITI (BRy, Certisign, ONR, Prodesp, Quicksoft, Safeweb, Serpro, Soluti, entre outras), sob o DOC-ICP-12 ([ITI, ACT](https://www.gov.br/iti/pt-br/assuntos/icp-brasil/autoridades-de-carimbo-do-tempo)). É serviço comercial e online, contratado com a ACT.
- **Validação:** o [VALIDAR do ITI](https://validar.iti.gov.br/) aceita assinaturas ICP-Brasil, GOV.BR e de acordos internacionais. Informa o titular do certificado e se o documento foi alterado depois de assinado. É online, mas não guarda os arquivos enviados. A página não descreve a verificação de conformidade a cada política.

### A1 e A3 no Windows

- **A1:** um arquivo `.pfx`/`.p12` que o titular importa ou aponta. A chave sai da memória do processo.
- **A3:** token ou cartão. O fabricante instala um *smart card minidriver*, e é por ele que o Base CSP/KSP do Windows (CNG/CryptoAPI) conversa com o cartão ([Microsoft, Smart Card Minidriver](https://learn.microsoft.com/en-us/windows-hardware/drivers/smartcard/smart-card-minidriver-overview)). Na prática, o certificado aparece no repositório pessoal do Windows e a assinatura vai por NCrypt, com o PIN pedido pelo próprio driver. A alternativa é PKCS#11 pela DLL do fabricante, via crate `cryptoki` (Apache-2.0).
- Usar o repositório do Windows cobre A1 importado e A3 com uma só porta, ao custo de código específico de Windows. É o mesmo raciocínio do adaptador Word da ADR 0044.

### Bibliotecas

| Opção | Linguagem | Licença | O que cobre | Lacuna para a ICP-Brasil |
|---|---|---|---|---|
| `pdf_signer` 0.3.3 | Rust | GPL-3.0+ (compatível) | PAdES B-B a B-LTA, carimbo RFC 3161 ([repositório](https://github.com/StrategicProjects/pdf_signer)) | Só PKCS#12; não trata `SignaturePolicyIdentifier`; o próprio projeto se chama "PoC backend" e tem 1 estrela. |
| `cryptographic-message-syntax` 0.28 | Rust | MPL-2.0 | CMS (RFC 5652) | Peça de baixo nível: o PDF incremental, o ByteRange, o DSS e a política ficam por conta do AIMOB. |
| `tsp-ltv` 0.7 | Rust | BSD-2-Clause | Carimbo RFC 3161, OCSP, LCR | Peça auxiliar. |
| `oxidize-pdf` 5.7 | Rust | MIT | Prepara a assinatura incremental | "PAdES is outside the scope" ([repositório](https://github.com/bzsanti/oxidizePdf)). |
| **Demoiselle Signer** 4.6.2 (SERPRO) | Java 8+ | LGPL-3.0 | CAdES, XAdES e PAdES "conforme as políticas do ITI" ([repositório](https://github.com/demoiselle/signer)) | Exige JRE e processo Java ao lado do Tauri. |
| **EU DSS** | Java 8+ | LGPL-2.1 | PAdES nos níveis ETSI, tokens ([repositório](https://github.com/esig/dss)) | Exige JRE; as políticas ICP-Brasil ficam por conta de quem integra. |

Não há biblioteca Rust que entregue PAdES com política ICP-Brasil pronta. O caminho só em Rust é compor CMS, carimbo, PDF incremental e política à mão e provar a conformidade no VALIDAR. O caminho por Java (Demoiselle) é o mais próximo de pronto, mas traz um runtime de dezenas de MB e contraria a instalação simples da [ADR 0042](../adr/0042-arquitetura-offline-tauri-sqlite.md).

### Interação com as outras candidatas

- A assinatura PAdES tem de ser aplicada depois do PDF/A, por atualização incremental. A validação veraPDF da candidata 3 deve rodar sobre o arquivo já assinado.
- A assinatura muda os bytes do PDF. O vínculo da ADR 0044 (hash do PDF em `report_pdfs`) precisaria distinguir o PDF derivado do PDF assinado.

### Esforço e bloqueadores

- **G.** Porta de assinatura com dois adaptadores (repositório do Windows e PKCS#12), montagem PAdES com política ICP-Brasil, cliente de ACT, coleta de LCR/OCSP para AD-RC/AD-RA, testes contra o VALIDAR e ADR nova.
- **Bloqueadores:**
  1. Nenhuma biblioteca Rust madura.
  2. O AD-RT em diante exige rede no momento da assinatura (ACT, LCR/OCSP), o que conflita com o offline-first. Só o AD-RB se assina offline.
  3. O carimbo é serviço pago, contratado com uma ACT.
  4. O avaliador precisa ter certificado ICP-Brasil A1 ou A3, com custo e renovação dele, fora do AIMOB.
  5. O A3 depende do driver do fabricante do token.

## Fontes consultadas

- Tauri v2: [Updater](https://v2.tauri.app/plugin/updater/), [Windows code signing](https://v2.tauri.app/distribute/sign/windows/), [Microsoft Store](https://v2.tauri.app/distribute/microsoft-store/).
- Microsoft: [SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation), [Publish your first Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app), [Artifact Signing quickstart](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart), [Artifact Signing FAQ](https://learn.microsoft.com/en-us/azure/artifact-signing/faq), [Artifact Signing pricing](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/), [Azure Retail Prices API](https://prices.azure.com/api/retail/prices?$filter=serviceName%20eq%20'Trusted%20Signing'), [Word ExportAsFixedFormat](https://learn.microsoft.com/en-us/office/vba/api/word.document.exportasfixedformat), [Smart Card Minidriver](https://learn.microsoft.com/en-us/windows-hardware/drivers/smartcard/smart-card-minidriver-overview).
- CA/Browser Forum: [Code Signing Baseline Requirements](https://cabforum.org/working-groups/code-signing/requirements/), [Ballot CSC-31](https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction).
- PDF/A: [LibreOffice PDF export params](https://help.libreoffice.org/latest/en-US/text/shared/guide/pdf_params.html), [LibreOffice licenças](https://www.libreoffice.org/about-us/licenses/), [Ghostscript pdfwrite](https://ghostscript.readthedocs.io/en/latest/VectorDevices.html), [Artifex licensing](https://artifex.com/licensing), [Ghostscript downloads](https://www.ghostscript.com/releases/gsdnld.html), [veraPDF CLI](https://docs.verapdf.org/cli/validation/), [veraPDF-library](https://github.com/veraPDF/veraPDF-library).
- ICP-Brasil: [IN ITI 33/2025](https://repositorio.iti.gov.br/instrucoes-normativas/IN2025_33_DOC_ICP_15.03.htm), [DOC-ICP-15.03 v9.0 compilado](https://www.gov.br/iti/pt-br/assuntos/legislacao/documentos-principais/IN2021_03_DOCICP15.03_compilada.pdf), [ACT credenciadas](https://www.gov.br/iti/pt-br/assuntos/icp-brasil/autoridades-de-carimbo-do-tempo), [VALIDAR](https://validar.iti.gov.br/), [MP 2.200-2/2001](https://www.planalto.gov.br/ccivil_03/mpv/antigas_2001/2200-2.htm).
- Bibliotecas: [pdf_signer](https://github.com/StrategicProjects/pdf_signer), [oxidize-pdf](https://github.com/bzsanti/oxidizePdf), [Demoiselle Signer](https://github.com/demoiselle/signer), [EU DSS](https://github.com/esig/dss); metadados e licenças pela API do crates.io (`pdf_signer`, `cryptographic-message-syntax`, `tsp-ltv`, `cryptoki`, `oxidize-pdf`).
- Repositório: `apps/desktop/src-tauri/src/updates.rs`, `apps/desktop/src-tauri/src/commands/updates.rs`, `scripts/release/windows.mjs`, `apps/desktop/src-tauri/tauri.conf.json`, `crates/aimob-core/src/report_pdf/`, ADRs [0042](../adr/0042-arquitetura-offline-tauri-sqlite.md) e [0044](../adr/0044-pdf-do-laudo-por-conversor-local.md).
