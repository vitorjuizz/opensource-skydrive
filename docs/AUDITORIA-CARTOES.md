# Cartões de auditoria: sete projetos

**Dono:** Claude. **Leitura:** 22 dez 2026. Complementa [AUDITORIA-PRIORITARIOS.md](../AUDITORIA-PRIORITARIOS.md) e segue o cartão do [PLANO-DE-AUDITORIA.md](../PLANO-DE-AUDITORIA.md). As decisões anteriores continuam valendo.

**Este documento não é parecer jurídico e não libera nenhum código.** Nada dos projetos foi copiado para este repositório.

## 1. Decisões

| Projeto | Licença lida | Pode estudar | Pode incorporar | Rejeitado |
|---|---|---|---|---|
| LowFly | MIT; o manifesto diz MIT OR Apache-2.0 | Sim | **Nada agora.** Candidato por módulo, após as condições do cartão | Clique por coordenada sem revisão; chave de API em arquivo de texto |
| Opensky | MIT | Sim | **Nada agora.** Só referência conceitual | Aprovação por voz; cartão que libera pagamento |
| open-skydive (Anil Matcha) | MIT, derivado do Freefall | Sim | **Nada agora.** Candidato só no cliente Windows, avaliado antes no Freefall | `--no-confirm`; nota de modelo como sinal de liberação; texto digitado em log |
| Open Skydive (Valen) | Apache-2.0 | Sim | **Nada agora.** Só referência conceitual | Cartão que aprova por contagem; serviço remoto padrão; download por espelho |
| Dive Makeup | Apache-2.0 | Sim | **Nada agora.** Só referência conceitual | Modo `full_auto` |
| Skylite | MIT | Sim | **Nada agora.** Só referência conceitual | Input sem aprovação por ação; registro da sessão em texto |
| Wingmate | Apache-2.0, derivado do Valen | Sim, mas prefira o Valen | **Não.** Fonte derivada e mais antiga | Cartão que aprova por contagem |

- **Pode estudar:** ler, comparar e descrever a ideia com nossas palavras.
- **Pode incorporar:** só depois de cumprir o cartão, abrir issue de rastreabilidade, passar por revisão de segurança e ter aceite do mantenedor.
- **Rejeitado:** não entra nem reescrito, porque contraria nossas regras.

## 2. Como foi verificado

| Fonte | O que prova |
|---|---|
| Código no commit fixado | O comportamento escrito, não o que ocorre em execução |
| `Cargo.lock`, com o manifesto de cada pacote baixado do crates.io | A licença **declarada** pelo autor |
| `package-lock.json` e PyPI | A licença declarada no registro |
| Página de releases | O que o projeto publica e afirma |
| README e documentos do projeto | Só o que o projeto **alega**; aparece aqui como "declara" |

Nada foi compilado, instalado ou executado, e nenhum binário publicado foi baixado. Assinaturas, tráfego real e identidade dos mantenedores não foram conferidos. As contagens de teste somam definições no código; ninguém aqui rodou esses testes. "Não localizado" quer dizer que a busca não achou, não que não exista.

## 3. LowFly

| Campo | Registro |
|---|---|
| Upstream | [`tombemol/lowfly`](https://github.com/tombemol/lowfly) em [`329936c8b5`](https://github.com/tombemol/lowfly/tree/329936c8b5b2a740410075dd9a25dba722a5942d); base declarada: DeskDive 0.4.1, commit `d602aeef` |
| Data do commit | 21 dez 2026; 63 commits, 1 autor |
| Licença | [MIT](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/LICENSE); o [manifesto](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/Cargo.toml#L9) declara MIT OR Apache-2.0, e só o texto MIT acompanha o aplicativo como licença própria |
| NOTICE | [`NOTICE`](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/NOTICE) herdado, [`THIRD_PARTY_NOTICES.md`](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/THIRD_PARTY_NOTICES.md) e pasta com 13 textos de licença |
| Dependências | 388 pacotes Rust no aplicativo; todas as licenças declaradas são permissivas ou têm opção permissiva. A interface Tauri tem outro `Cargo.lock`, com 385 pacotes não conferidos |
| Build | Rust 1.89, scripts PowerShell e submódulo do Freefall |
| Permissões | captura de tela, microfone, UI Automation e hooks globais; declara não pedir elevação |
| Processos | aplicativo ou daemon residente, HUD, servidores locais de voz e visão |
| IPC | named pipe no Windows com verificação do SID do usuário; MCP por stdio |
| Rede | provider escolhido: OpenAI, Anthropic, Gemini, DeepSeek, Cerebras, OpenRouter e outros; serviços locais em loopback |
| Armazenamento | histórico, uso e memória persistente em disco; gravação sob comando. Chaves em [arquivo com ACL do usuário](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/README.md#L129) |
| Input | `SendInput` com marca própria; [separa físico de injetado](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/src/desktop/win32/input.rs#L301) |
| Testes | cerca de 1.450 testes Rust; CI no Windows com clippy, `cargo audit`, `npm audit` e busca de segredos |
| Releases | nenhuma tag; [empacotamento desativado](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/desktop/src-tauri/tauri.conf.json#L31) |
| Assinatura | não localizada |
| SBOM | não localizada |
| **Decisão** | **Código permissivo possível**, por módulo. Melhor referência para UIA, máscara de senha e pt-BR no Windows |

**Aproveitar como ideia:** campo de senha com [estado desconhecido tratado como protegido](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/src/desktop/win32/uia_plan.rs#L141), máscara antes e depois de redimensionar, HUD ativo só se estiver fora da captura.

**Problemas**

- [Clique em coordenada não pede revisão](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/src/control/gate.rs#L274), como no DeskDive. Nossa S-04 exige cartão.
- [A lista de palavras](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/apps/lowfly/src/control/gate.rs#L231) tem enviar, excluir, apagar, pagar e comprar, mas não Pix, boleto, transferir, publicar ou instalar.
- A documentação [exige Credential Manager ou DPAPI](https://github.com/tombemol/lowfly/blob/329936c8b5b2a740410075dd9a25dba722a5942d/docs/SECURITY.md#L23), mas o README descreve chaves em arquivo de texto. Os dois não batem.

**Condições:** comparar cada módulo com o DeskDive original; resolver a licença dupla; completar textos de terceiros; compilar em máquina descartável; passar nas suítes AV-UIA, AV-APR, AV-STL e AV-TKO.

## 4. Opensky

| Campo | Registro |
|---|---|
| Upstream | [`saadkamal/opensky`](https://github.com/saadkamal/opensky) em [`507f440588`](https://github.com/saadkamal/opensky/tree/507f4405883fc726b03998ecbee3a0716af8ca1d) |
| Data do commit | 23 dez 2026 no fuso do autor, ainda 22 no Brasil; 755 commits, 33 nomes de autor |
| Licença | [MIT](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/LICENSE) |
| NOTICE | arquivo não localizado; o pacote inclui as licenças de Whisper e llama.cpp |
| Dependências | 300 pacotes npm no lock, 40 de execução. Licenças permissivas; `argparse` declara Python-2.0. MPL-2.0 aparece só em ferramenta de desenvolvimento |
| Build | Node 24, Electron e `electron-builder`; compila Whisper, llama.cpp e um auxiliar em C# |
| Permissões | captura, acessibilidade, microfone e atalho global |
| Processos | Electron, auxiliar de UI Automation, Whisper, llama.cpp e processo do Codex quando escolhido |
| IPC | canais do Electron e mensagens com os auxiliares; linha de comando pela instância única |
| Rede | provider escolhido; servidores locais em loopback; atualização pelo GitHub |
| Armazenamento | preferências e workflows em texto; chaves pelo `safeStorage` do Electron; gravação de tela sob comando |
| Input | `SendInput` por biblioteca nativa; tomada de controle por [estado das teclas](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/app/native.js#L144) |
| Testes | cerca de 1.360 em 97 arquivos; CI em três sistemas, com auditoria de pacotes |
| Releases | tags até v0.9.9. A página lida, cópia de 15 dez, listava v0.6.3 com `SHA256SUMS` |
| Assinatura | declara instalador Windows assinado; há [verificação do assinante](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/scripts/verify-windows.ps1#L4) no projeto. Não conferimos o binário |
| SBOM | não localizada |
| **Decisão** | **Referência conceitual.** Arquitetura Electron, fora do nosso core |

**Aproveitar como ideia:** texto do cartão feito do que o computador vê, e não da explicação do modelo; caracteres invisíveis exibidos; [prazo vencido nega](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/app/controls/review.js#L269); verificação do instalador depois de publicado; processo público de revisão de segurança.

**Problemas**

- [Aceita "permitir" falado](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/app/controls/answer.js#L16). Só pagamento, exclusão, comando e alvo desconhecido [exigem a mão](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/app/controls/cost.js#L221), então envio pode ser aprovado por voz. Nossa regra proíbe toda aprovação por voz.
- Há [cartão para pagar](https://github.com/saadkamal/opensky/blob/507f4405883fc726b03998ecbee3a0716af8ca1d/app/controls/question.js#L102). Nossa POL-11 bloqueia sempre.
- O projeto avisa que comandos de captura substituem o clipboard e que programas de histórico podem guardar cópia.

## 5. open-skydive (Anil Matcha)

| Campo | Registro |
|---|---|
| Upstream | [`Anil-matcha/open-skydive`](https://github.com/Anil-matcha/open-skydive) em [`ccca466599`](https://github.com/Anil-matcha/open-skydive/tree/ccca46659947037fbd21566807e83c683329b83c). **Não é** o `aninstein/openskydive`, GPL-3.0 |
| Data do commit | 19 dez 2026; 47 commits, 8 nomes de autor |
| Licença | [MIT](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/LICENSE), com copyright dos contribuidores do **Freefall** como obra original |
| NOTICE | não localizado; a origem está no próprio `LICENSE` |
| Dependências | 415 pacotes Rust com licença declarada permissiva ou com opção permissiva; um deles inclui fontes OFL-1.1 e Ubuntu. Python com versões exatas; `certifi` é MPL-2.0 |
| Build | Python 3.11 ou superior, Swift no Mac, Rust 1.85 nos clientes Windows e Linux |
| Permissões | tela, acessibilidade e monitoramento de entrada; hooks globais no Windows |
| Processos | servidor "brain" em Python e cliente nativo; servidores locais opcionais |
| IPC | WebSocket em loopback; canal de controle com token aleatório no Windows; MCP por stdio ou HTTP local |
| Rede | provider escolhido e serviço de decisão; atualização só quando o usuário pede ou autoriza |
| Armazenamento | um JSONL por sessão, [com o texto digitado](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/src/openskydive/telemetry.py#L5); imagens não são gravadas |
| Input | `SendInput` com [marca própria](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/clients/windows/src/hooks.rs#L7) |
| Testes | 726 em Python e 117 em Rust, sem contar Swift; CI em três sistemas, CodeQL, Scorecard e `cargo-deny` |
| Releases | tags até v0.1.4. A página lida, cópia de 16 dez, listava v0.1.0 |
| Assinatura | declara DMG assinado e notarizado; o MSI [não é assinado pelo script](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/clients/windows/packaging/build-msi.ps1#L133) |
| SBOM | o workflow de release gera [SPDX](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/.github/workflows/release.yml#L210) e [atestado de origem](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/.github/workflows/release.yml#L217). Arquivo publicado não conferido |
| **Decisão** | **Código permissivo possível**, só no cliente Windows. Avaliar primeiro o Freefall, que é a origem |

**Aproveitar como ideia:** SBOM e atestado no release; atualização com assinatura Ed25519 e chave fora do GitHub; [senha desconhecida tratada como segredo](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/clients/windows/src/win/ax.rs#L91); versões exatas.

**Problemas**

- [`--no-confirm`](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/src/openskydive/cli.py#L1246) dispensa confirmação para enviar, apagar, pagar e usar credenciais.
- A liberação depende de uma nota de risco dada por modelo, com piso por palavras. Nossa POL-01 proíbe modelo na decisão.
- [Os termos em português](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/src/openskydive/decide/local.py#L43) não incluem enviar, pagar, comprar, publicar, Pix ou boleto.
- O [WebSocket principal](https://github.com/Anil-matcha/open-skydive/blob/ccca46659947037fbd21566807e83c683329b83c/src/openskydive/server/__init__.py#L184) barra navegadores pela origem, mas não localizamos token ali. Outro programa local poderia conectar; falta teste dinâmico.

## 6. Open Skydive (Valen)

| Campo | Registro |
|---|---|
| Upstream | [`Valen-Team/open-skydive`](https://github.com/Valen-Team/open-skydive) em [`9101f176d2`](https://github.com/Valen-Team/open-skydive/tree/9101f176d2e461d67bc584d144fce055542c7e31); `janfengye/open-skydive-valen` é cópia |
| Data do commit | 22 dez 2026; 321 commits, 30 nomes de autor |
| Licença | [Apache-2.0](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/LICENSE) |
| NOTICE | `NOTICE` na raiz não localizado; avisos em `docs/licenses` e `tools/licenses` |
| Dependências | 71 pacotes npm, 29 de execução; licenças declaradas permissivas. Modelos de voz têm licença própria |
| Build | Node 24, Electron 45 e NSIS |
| Permissões | tela, acessibilidade, microfone e atalho global |
| Processos | Electron, trabalhadores de acessibilidade e voz, e Codex quando ligado |
| IPC | HTTP em [loopback obrigatório](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/desktop/bridge.mjs#L625), com token e arquivo de descoberta; MCP por stdio |
| Rede | provider escolhido e [`api.valen-team.workers.dev`](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/desktop/valen-decision.mjs#L4), serviço de decisão que vem [como padrão](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/.env.example#L72) |
| Armazenamento | preferências e workflows no armazenamento da interface; pacotes de voz e atualização em disco |
| Input | `SendInput` por biblioteca nativa; tomada de controle por [`GetLastInputInfo`](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/desktop/windows.mjs#L171), sem hook |
| Testes | cerca de 1.290; CI no Linux e no Windows |
| Releases | tags até v0.6.3. A página lida, cópia de 17 dez, listava v0.6.0 com `.sha256` por arquivo |
| Assinatura | na v0.6.0, declara instaladores **sem assinatura**; o workflow atual prevê SignPath |
| SBOM | não localizada |
| **Decisão** | **Referência conceitual** |

**Aproveitar como ideia:** [piso de segurança](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/src/safety-floor.mjs#L302) aplicado em todos os modos; Turbo [nunca restaurado do disco](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/src/safety-floor.mjs#L22); segundo modelo que confere o alvo sem ver a primeira resposta.

**Problemas**

- [O cartão aprova sozinho](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/src/session.mjs#L1092) depois de 2,5 s em certos cliques comuns. Silêncio não é consentimento; na nossa INV-10, prazo vencido cancela.
- O piso pede confirmação em campo de senha e pagamento. Aqui os dois são bloqueados, sem opção de aprovar.
- O serviço de decisão pode receber capturas e transcrições. Não localizamos política de retenção no repositório.
- O programa pode baixar o Codex por [espelhos do GitHub](https://github.com/Valen-Team/open-skydive/blob/9101f176d2e461d67bc584d144fce055542c7e31/desktop/codex-bootstrap.mjs#L33). Há SHA-256 fixo, mas nossa rota exige que o usuário instale a CLI oficial.

## 7. Dive Makeup

| Campo | Registro |
|---|---|
| Upstream | [`web-casa/divemakeup`](https://github.com/web-casa/divemakeup) em [`f315adddf6`](https://github.com/web-casa/divemakeup/tree/f315adddf64a2f48ae091cdad455ef821d4f7769) |
| Data do commit | 22 dez 2026; 88 commits, 4 nomes de autor |
| Licença | [Apache-2.0](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/LICENSE). O changelog informa mudança retroativa de licença em versões anteriores |
| NOTICE | [`THIRD_PARTY_NOTICES.md`](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/THIRD_PARTY_NOTICES.md) e `third_party/NOTICE.md`, com versão [diferente](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/THIRD_PARTY_NOTICES.md#L6) da usada no [`go.mod`](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/go.mod#L8) |
| Dependências | 28 módulos Go, 7 diretos. O projeto declara MIT, BSD, ISC e Apache-2.0; **não confirmamos** cada módulo |
| Build | Go 1.27 sem CGO; pacotes para três sistemas |
| Permissões | leitura: tela e microfone opcional. Controle: também acessibilidade, input e hooks |
| Processos | separados em `dive`, `dive-broker`, `dive-approval`, `dive-runtime`, `dive-supervisor`, `dive-launcher` e `dive-mcp` |
| IPC | socket local com permissões do usuário e mensagens com HMAC por processo |
| Rede | provider escolhido; modelos locais em loopback; downloads com SHA-256 |
| Armazenamento | SQLite com [pedido](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/internal/store/sqlite_store.go#L297), resumo de passos, anotações e eventos; chaves no cofre do sistema |
| Input | `SendInput` e escrita no clipboard; hooks de mouse e teclado. Uso da marca de injeção não localizado |
| Testes | cerca de 1.080, com suítes de segurança; CI e verificações estáticas |
| Releases | changelog em v0.7.13. A página lida, cópia de 18 dez, listava v0.4.2 com 17 arquivos |
| Assinatura | declara macOS assinado e notarizado; **Windows sem assinatura** |
| SBOM | não localizada; `SHA256SUMS` previsto no workflow |
| **Decisão** | **Referência conceitual**, a melhor para separar processos |

**Aproveitar como ideia:** programa de leitura separado do que age; aprovação em processo próprio; [voz proibida em ação de alto risco](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/internal/broker/risk_policy.go#L36); [três respostas para senha](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/internal/privacy/password_guard.go#L34): enviar, cobrir ou reter; pausa após queda, sem repetir.

**Problemas**

- [`full_auto`](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/internal/broker/risk_policy.go#L363) dispensa todos os cartões, salvo destino de aplicativo ou site inválido. Também [pula a checagem](https://github.com/web-casa/divemakeup/blob/f315adddf64a2f48ae091cdad455ef821d4f7769/internal/broker/broker.go#L2037) de campo seguro e aplicativo sensível. O texto se apresenta como opção para máquina virtual, mas está no produto.
- A lista de idiomas não inclui português.
- O pedido do usuário é gravado em texto. Nossa política não grava por padrão.
- A declaração de código limpo é do próprio autor. Não a verificamos.

## 8. Skylite

| Campo | Registro |
|---|---|
| Upstream | [`lzdfc726/skylite`](https://github.com/lzdfc726/skylite) em [`6fa6636768`](https://github.com/lzdfc726/skylite/tree/6fa6636768ea611be185c996e3758908063cb640) |
| Data do commit | 22 dez 2026; **4 commits, 1 autor**. Histórico curto demais para avaliar origem |
| Licença | [MIT](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/LICENSE) |
| NOTICE | não localizado |
| Dependências | 14 diretas em Python, com licenças permissivas no PyPI. **Sem lockfile** e com [faixas de versão](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/pyproject.toml#L22), portanto o build não é reprodutível. Transitivas não conferidas |
| Build | Python 3.11 ou superior, Windows 11 |
| Permissões | tela, microfone, UI Automation e input |
| Processos | aplicativo Python, navegador Playwright para tarefas e auxiliares de voz |
| IPC | servidor local não localizado |
| Rede | Gemini Live, um serviço "relay" configurável, buscadores e bases de artigos |
| Armazenamento | [JSONL por sessão](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/metrics.py#L122) em `runs/`, com configuração e eventos; anotações e documentos na mesma pasta; chaves em `.env` |
| Input | [`SendInput`](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/windows.py#L121); parada por [leitura da tecla Esc](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/windows.py#L53), sem hook |
| Testes | cerca de 790; **nenhum workflow de CI** |
| Releases | nenhuma tag |
| Assinatura | não localizada |
| SBOM | não localizada |
| **Decisão** | **Referência conceitual** |

**Aproveitar como ideia:** UIA primeiro e OCR local depois; [exclusão de campo de senha](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/uia.py#L68) na leitura; modos separados de prévia, [sem clique](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/control.py#L55) e com clique; recusa de alvo ambíguo.

**Problemas**

- Não localizamos cartão de aprovação por ação. A proteção é o modo escolhido e uma [lista de rótulos](https://github.com/lzdfc726/skylite/blob/6fa6636768ea611be185c996e3758908063cb640/openskidive/desktop_actions.py#L102) em chinês e inglês.
- Tomada de controle pelo mouse e marca de entrada injetada não localizadas.

## 9. Wingmate

| Campo | Registro |
|---|---|
| Upstream | [`Aadhihub/wingmate`](https://github.com/Aadhihub/wingmate) em [`d5fab96841`](https://github.com/Aadhihub/wingmate/tree/d5fab96841bb9c26ebe86566bc01da2924c110fe); base declarada: Open Skydive (Valen) |
| Data do commit | 16 dez 2026; 11 commits, 1 autor, todos no mesmo dia |
| Licença | [Apache-2.0](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/LICENSE) |
| NOTICE | [`NOTICE`](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/NOTICE) informa a origem e resume as mudanças |
| Dependências | 73 pacotes npm, 29 de execução; licenças declaradas permissivas |
| Build | Node 24, Electron 45 e NSIS |
| Permissões | tela, microfone e input |
| Processos | Electron, trabalhadores de voz e narrador do sistema |
| IPC | HTTP em loopback com token; MCP por stdio |
| Rede | provider escolhido e o [mesmo serviço do Valen](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/desktop/valen-decision.mjs#L3), operado por terceiro em relação ao Wingmate |
| Armazenamento | preferências da interface e segredos no armazenamento seguro do sistema |
| Input | `SendInput` por biblioteca nativa |
| Testes | 279, contra cerca de 1.290 no Valen atual |
| Releases | v0.4.0, com `.sha256` por arquivo |
| Assinatura | declara instaladores **sem assinatura** e macOS sem notarização |
| SBOM | não localizada |
| **Decisão** | **Rejeitado como fonte de código.** Quem precisar da ideia deve estudar o Valen |

**Problemas**

- [O cartão aprova sozinho](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/src/session.mjs#L311) cliques comuns depois de [2,5 s](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/src/session.mjs#L6), e a contagem vem [ligada por padrão](https://github.com/Aadhihub/wingmate/blob/d5fab96841bb9c26ebe86566bc01da2924c110fe/src/session.mjs#L30) no modo desktop.
- O módulo de piso de segurança do Valen atual não existe aqui.
- Não localizamos aviso de alteração nos arquivos modificados que abrimos. Se isso atende à licença é questão para revisão jurídica.

## 10. O que muda para nós

| Lição | Onde já está coberta | O que falta |
|---|---|---|
| Prazo vencido nunca aprova | INV-10, AV-APR-03 | implementar e testar no cartão real |
| Nenhum modo dispensa cartão, nem em máquina virtual | POL-07, POL-08 | teste que procure essa opção no build |
| Voz não aprova nada | POL-06, seção 4 da policy | implementar |
| Português precisa de lista própria | S-02 e dicionário da policy | implementar; nenhum dos sete cobre Pix e boleto |
| Texto digitado não vai para log | DAD-08, seção 5 da policy | [JOURNAL-E-REPLAY-SECURE.md](JOURNAL-E-REPLAY-SECURE.md) |
| Provider não instala nem baixa CLI | PLN-01 | regra explícita no adaptador |
| SBOM e atestado no release | AV-SUP-02 | workflow de release, que ainda não existe |

## 11. Pendências

| Pendência | Vale para | Responsável |
|---|---|---|
| Texto real da licença de cada dependência, e não só o campo declarado | todos | Claude |
| Licença dos módulos Go e das dependências Python transitivas | Dive Makeup, Skylite, Anil Matcha | Claude |
| Cartão do Freefall, origem de dois projetos | novo candidato | Claude |
| Comparação arquivo a arquivo com a origem | LowFly, Anil Matcha, Wingmate | Claude |
| Assinatura, hash e SBOM dos arquivos publicados | Opensky, Anil Matcha, Valen, Dive Makeup | Codex, em máquina descartável |
| Compilação e tráfego real | LowFly | Codex |
| Parecer sobre licença dupla, avisos e obras derivadas | todos | Mantenedor, com advogado |
