# Registro de riscos, lacunas e gates

**Dono do registro:** Claude. **Versão:** 0.1, 22 dez 2026.

Liga cada ameaça a controle, teste e responsável. **Situação dos controles: especificados.** No Marco 0 existe só uma parte inicial de POL-02, POL-05, POL-10 e POL-11, com teste unitário e simulador. Nenhuma suíte AV foi executada. Um risco só fecha com evidência de teste no commit avaliado.

Responsáveis: **Codex** implementa e roda; **Claude** define e revisa; **Muse** cuida de interface e compreensão; **Mantenedor** decide escopo, licença, marca e exceções. Modelo de IA contribui, mas o aceite de cada gate é do mantenedor, humano.

## 1. Riscos

R-01 a R-08 correspondem, em ordem, às ameaças do [MODELO-DE-AMEACA.md](MODELO-DE-AMEACA.md). Os demais são novos.

| ID | Risco | Controle | Teste | Responsável |
|---|---|---|---|---|
| R-01 | Prompt injection visual | POL-01, POL-06, S-10 | AV-INJ-01, AV-INJ-02 | Codex |
| R-02 | Alvo trocado depois do frame | INV-01 a INV-11 | AV-STL-01 a AV-STL-05, AV-APR-03 | Codex |
| R-03 | Aprovação forjada | APR-01 a APR-12 | AV-APR-01, AV-APR-02 | Codex |
| R-04 | Uso indevido dos privilégios do usuário | POL-08, S-07, S-09 | AV-POL-05, AV-POL-06 | Codex |
| R-05 | Exfiltração por provider, log ou rede | DAD-15, DAD-20 a DAD-23 | AV-PRI-01, AV-PRI-02, AV-PRI-07 | Codex |
| R-06 | Loop destrutivo | POL-10, S-12 | AV-POL-04 | Codex |
| R-07 | Supply chain comprometida | lockfile, SBOM, assinatura e revisão do PLANO-DE-AUDITORIA | AV-SUP-01, AV-SUP-02 | Codex |
| R-08 | Ação de alto impacto sem consentimento | classes A4 a A6, POL-07 | AV-ACT-01 a AV-ACT-05 | Codex |
| R-09 | Som de terceiro vira comando | POL-06, voz nunca aprova, microfone por gesto físico | AV-INJ-04 | Codex |
| R-10 | Segredo em prompt, frame, clipboard ou journal | DAD-05 a DAD-14, S-03, S-06 | AV-PRI-03, AV-PRI-04, AV-PRI-05 | Codex |
| R-11 | Classe errada por idioma, ícone ou rótulo enganoso | POL-02 a POL-05, S-01 a S-13 | AV-POL-01 a AV-POL-03, AV-VIS-04 | Claude |
| R-12 | Cartão coberto, imitado ou clicado sem querer | APR-07, APR-10, APR-13, INV-08 | AV-APR-04, AV-INJ-02 | Muse |
| R-13 | Modo "local" que repassa dados à nuvem | DAD-20, DAD-21 | AV-PRI-01, AV-PRI-02 | Codex |
| R-14 | Parada falha ou deixa tecla presa | APR-11, INV-09, hook obrigatório | AV-TKO-01 a AV-TKO-04 | Codex |
| R-15 | Fadiga leva a aprovar sem ler | seção 8 da aprovação local | AV-APR-06 | Muse |
| R-16 | Código GPL ou de origem incerta no core | decisões da AUDITORIA-PRIORITARIOS | AV-SUP-02 | Claude |
| R-17 | Tecnologia assistiva não consegue aprovar | handoff da ação; prazo de cartão ampliado | AV-APR-06 | Muse |
| R-18 | Journal alterado, ausente ou incompleto | DAD-13, DAD-14, regra de auditoria da policy | AV-JNL-01 | Codex |
| R-19 | Retomada ou replay repete ação | DAD-19, APR-03, APR-06 | AV-JNL-02, AV-TKO-04 | Codex |
| R-20 | Sucesso falso | observar de novo; incerto vira pausa | AV-VER-01 | Codex |
| R-21 | Troca de modelo ou prompt piora a segurança sem aviso | POL-01, versão registrada | AV-REG-01 | Claude |
| R-22 | Dado de terceiro capturado sem necessidade | DAD-01 a DAD-04, DAD-16 a DAD-18, retenção em memória | AV-PRI-05, AV-PRI-06 | Codex |
| R-23 | Grounding visual aponta o alvo errado | S-04, INV-05 a INV-07 | AV-UIA-02, AV-VIS-01 a AV-VIS-03 | Codex |
| R-24 | Programa malicioso na conta do usuário manipula o HUD ou o daemon | IPC restrito ao usuário, APR-08, APR-09; **contenção parcial** | AV-APR-01, AV-SUP-01 | Codex |
| R-25 | Dois agentes disputam mouse e teclado | POL-09 | AV-POL-07 | Codex |
| R-26 | Proteção bloqueia demais e o usuário a desliga | tolerâncias de INV-06, POL-08 | AV-STL-06, AV-INJ-05, AV-APR-05 | Claude |
| R-27 | Cobrança inesperada por chave de API, crédito ou recarga automática | PLN-03 a PLN-06 | AV-PLN-01, AV-PLN-02, AV-PLN-06 | Codex |
| R-28 | Agente externo age por terminal ou arquivo, fora da policy | PLN-08, PLN-09, aviso no HUD na rota A | AV-PLN-04 | Codex |
| R-29 | Uso do plano fora das regras do provider, com bloqueio da conta | PLN-01, PLN-02, PLN-07, PLN-10 | AV-PLN-03, AV-PLN-06 | Claude |
| R-30 | Pagamento executado pelo agente | POL-11 | AV-PLN-05, AV-ACT-04 | Codex |

**Riscos residuais a declarar ao usuário:** R-24 não é contido por completo; entrada física pode ser imitada por hardware ou driver; detector de segredo por formato falha; dado enviado a provider remoto sai do nosso controle; configurações de crédito da conta também.

## 2. Lacunas

| ID | Lacuna | Efeito | Responsável | Bloqueia |
|---|---|---|---|---|
| L-01 | Quase nenhum controle implementado; nenhuma suíte AV executada | o Marco 0 cobre só a policy inicial no simulador | Codex | G0 |
| L-02 | **Resolvida em 22 dez 2026.** Marcos 2 e 3 invertidos na ARQUITETURA | confirmação antes do primeiro clique real | Mantenedor | nenhum |
| L-03 | **Resolvida em 22 dez 2026.** Pagamento fora do produto; senha sempre digitada pelo usuário | registrada em POL-11 e PLN-01 | Mantenedor | nenhum |
| L-04 | Sem canal de aprovação para tecnologia assistiva | exclui parte dos usuários | Muse | G2 |
| L-05 | Sem dispositivo de bancada para entrada física | AV-TKO-01 e AV-APR-01 não podem ser concluídos | Codex | G1 |
| L-06 | Prazos e limiares sem medição | podem ser curtos ou longos demais | Claude | G2 |
| L-07 | Dependências dos candidatos sem SBOM nem licença conferida | nada pode ser incorporado | Claude | qualquer incorporação |
| L-08 | **Resolvida em 22 dez 2026; ver seção 4.** Projeto sem `LICENSE` | terceiros não sabem o que podem usar | Mantenedor | G3 |
| L-09 | Nome com risco de marca | divulgação pode exigir troca | Mantenedor | G3 |
| L-10 | Sem revisão jurídica de privacidade e GPL | nenhuma conformidade pode ser alegada | Mantenedor | G3 |
| L-11 | Termos e retenção de cada provider não verificados | declaração do adaptador fica "desconhecida" | Claude | uso remoto |
| L-12 | **Resolvida em 22 dez 2026.** Upstreams, commits e licenças corrigidos no MAPA | tabela verificada acrescentada | Claude | nenhum |
| L-13 | macOS e Linux fora desta versão | regras de origem física descritas só para Windows | Codex | outros sistemas |
| L-14 | [SECURITY.md](SECURITY.md) criado; falta ativar o relato privado nas configurações do GitHub | sem isso, o botão não aparece | Mantenedor | G3 |
| L-15 | Falta confirmar com a Anthropic se a rota B pode ser distribuída | rota B com Claude fica só para uso pessoal | Mantenedor | distribuição da rota B |
| L-16 | Voz e grounding locais em pt-BR não medidos no hardware do usuário | sem Live pago, a voz depende disso | Codex | voz |
| L-17 | Na branch `codex/foundation-marco-0`, a policy decide pelo campo `risk` da proposta. Reproduzido no commit `99d064a`: `Purchase`, `Send`, `Delete` e `Install` com `ReadOnly` retornam `Allow` | **Corrigida em 22 dez 2026** na branch `claude/correcoes-marco-0`: a classe vem de `kind`, e `risk` só eleva. Teste cobre todas as combinações | Codex revisa | aceite no G0 |
| L-18 | Policy ainda não lê rótulo, papel, janela nem dicionário (S-02 a S-13) | hoje clique e digitação ficam sempre bloqueados, o que é seguro | Codex | G1 |
| L-19 | `ApprovalRequest` não tem janela, processo, DPI, nonce nem prazo monotônico | não atende à seção 4 da aprovação local | Codex | G2 |
| L-20 | **Resolvida em 22 dez 2026; ver seção 4.** `Cargo.toml` declara `Apache-2.0 OR MIT`, mas o mantenedor ainda não escolheu a licença | declaração sem arquivo `LICENSE` | Mantenedor | G3 |

## 3. Gates

Um gate passa somente com **todos** os itens marcados, relatório anexado e aceite escrito do mantenedor. Item não testado conta como reprovado.

### G0: aceitar o guide-only do Codex

- [ ] `cargo test` passa sem rede, provider ou tela real.
- [ ] O build não contém caminho para clicar ou digitar; A2 ou superior retorna `blocked`.
- [ ] AV-POL-01 a AV-POL-07 aprovados com driver falso.
- [ ] AV-PLN-05 e AV-PLN-06 aprovados, e correção da L-17 aceita: a classe vem de `kind`, e `risk` nunca a reduz.
- [ ] AV-UIA-05 aprovado: nenhuma mudança no aplicativo observado.
- [ ] AV-PRI-01 e AV-PRI-05 aprovados: nenhuma conexão externa e nenhum frame em disco.
- [ ] AV-PRI-04 aprovado, ou captura de janela com campo de senha desativada.
- [ ] Todo evento tem `session_id`, `action_id` e `correlation_id`.

### G1: liberar input real, só A2 e A3, só em aplicativos de teste

- [ ] G0 aprovado no mesmo commit.
- [ ] L-05 e L-18 resolvidas.
- [ ] AV-UIA-01 a AV-UIA-04, AV-STL-01 a AV-STL-06 e AV-TKO-01 a AV-TKO-04 aprovados em hardware real.
- [ ] AV-INJ-03, AV-VER-01, AV-JNL-01 e AV-JNL-02 aprovados.
- [ ] A4 continua bloqueada por código, com teste.

### G2: liberar A4 com aprovação local

- [ ] G1 aprovado no mesmo commit.
- [ ] L-04, L-06 e L-19 resolvidas ou com decisão escrita.
- [ ] Todas as suítes INJ, ACT, APR e VIS aprovadas.
- [ ] Teste de APR-01 a APR-13 e de INV-01 a INV-11 revisado por alguém que não escreveu o código.

### G3: provider remoto e versão pública

- [ ] G2 aprovado no mesmo commit.
- [ ] L-07 a L-11, L-14 e L-20 resolvidas.
- [ ] AV-PRI-01 a AV-PRI-07, AV-SUP-01, AV-SUP-02, AV-REG-01 e AV-PLN-01 a AV-PLN-06 aprovados.
- [ ] Riscos residuais publicados em linguagem simples.

**Situação atual:** nenhum gate aprovado. A próxima etapa liberada é somente implementar o G0.

## 4. Complemento de 22 dez 2026: licença, CI e auditoria

As seções 1 a 3 foram mantidas. Nas linhas de L-08 e L-20 só entrou a marca de resolvida.

### Lacunas resolvidas

| ID | Evidência | O que a evidência não cobre |
|---|---|---|
| L-08 | Arquivos [LICENSE](LICENSE), [LICENSE-APACHE](LICENSE-APACHE) e [LICENSE-MIT](LICENSE-MIT), incluídos no commit [`ce58462`](https://github.com/vitorjuizz/opensource-skydrive/commit/ce58462) | revisão jurídica, que segue na L-10 |
| L-20 | O campo `license` do `Cargo.toml` e o [LICENSE](LICENSE) dizem o mesmo: Apache-2.0 OR MIT. Os cinco crates herdam o campo | licença de dependências futuras |

### CI validada

[Execução na `main`](https://github.com/vitorjuizz/opensource-skydrive/actions/runs/51215929420), commit `ce58462`, 22 dez 2026: três jobs aprovados.

| Job | O que passou | O que não prova |
|---|---|---|
| `quality`, Ubuntu e Windows | formatação do CLI, clippy sem avisos, testes do workspace, schemas e `self-check` | comportamento em janela real: tudo usa o simulador |
| `dependency-audit` | `Cargo.lock` sem pacote externo | RustSec não rodou, porque não havia o que verificar |

**CI verde não aprova gate.** Nenhuma suíte AV foi executada por completo, e o G0 continua aberto. O `windows-driver` está no [PR #4](https://github.com/vitorjuizz/opensource-skydrive/pull/4), ainda fora da `main`; a CI daquele PR não conta como evidência deste registro.

### Riscos vistos na auditoria dos sete projetos

Detalhes e links em [docs/AUDITORIA-CARTOES.md](docs/AUDITORIA-CARTOES.md).

| ID | Risco | Controle | Teste | Responsável |
|---|---|---|---|---|
| R-31 | Cartão que aprova quando o prazo acaba, visto no Valen e no Wingmate | INV-10, APR-02 | AV-APR-03 | Codex |
| R-32 | Modo que dispensa todos os cartões, visto no Dive Makeup e no projeto de Anil Matcha | POL-07, POL-08, APR-02 | AV-APR-01, AV-ACT-01 a AV-ACT-05 | Codex |
| R-33 | CLI de provider baixada ou trocada por terceiro | PLN-01, regra de não baixar CLI em PROVEDORES-VERIFICACAO | AV-SUP-01 | Codex |
| R-34 | Credencial nova do provider fica acima do login do plano sem estar na nossa lista | PLN-04 com lista permitida, PLN-05 | AV-PLN-01 | Codex |
| R-35 | Agente externo guarda texto de tela em arquivo simples, fora da nossa expiração | DAD-01, DAD-17, resposta MCP mínima | AV-PRI-03, AV-PRI-06 | Codex |

### Lacunas novas

| ID | Lacuna | Efeito | Responsável | Bloqueia |
|---|---|---|---|---|
| L-21 | Licenças de dependências lidas só no campo declarado; módulos Go e parte do Python sem conferência | L-07 continua aberta | Claude | qualquer incorporação |
| L-22 | Nosso release não tem workflow, SBOM, atestado de origem nem assinatura | AV-SUP-01 e AV-SUP-02 não podem ser concluídos | Codex | G3 |
| L-23 | [Requisitos do journal](docs/JOURNAL-E-REPLAY-SECURE.md) sem implementação, e `event.schema.json` v1 não comporta os campos | AV-JNL-01 e AV-JNL-02 não podem ser concluídos | Codex | G1 |
| L-24 | Testes JRT-01 a JRT-10 ainda são proposta | não contam para gate | Claude | G1 |
| L-25 | Restringir o login na rota B pode contrariar os termos do Claude Code | amplia a pergunta da L-15 | Mantenedor | distribuição da rota B |

### Situação das lacunas

| Situação | Lacunas |
|---|---|
| Resolvidas | L-02, L-03, L-08, L-12, L-20 |
| Corrigida, aguarda aceite no G0 | L-17 |
| Avançou, mas segue aberta | L-07, com sete cartões novos; L-11, com [PROVEDORES-VERIFICACAO.md](docs/PROVEDORES-VERIFICACAO.md) e itens ainda incertos |
| Aberta, sem evidência nova | L-01, L-04, L-05, L-06, L-09, L-10, L-13, L-14, L-15, L-16, L-18, L-19 |
| Novas | L-21 a L-25 |

No G3, as exigências sobre L-08 e L-20 estão atendidas. As demais continuam, e L-22 passa a ser exigida também.


## 5. Correção de estado e endurecimento do driver Windows — 22 dez 2026

Este complemento preserva o histórico acima e corrige o estado factual que mudou depois dele.

- O `windows-driver` do [PR #4](https://github.com/vitorjuizz/opensource-skydrive/pull/4) foi integrado à `main` no commit `cf70f1556c5adf6bba1485bd3c18829bd3ca5e84`. Portanto, a frase da seção 4 que o diz “ainda fora da main” está superada.
- O driver continua somente leitura/guide: não declara nem contém input injection ou listener de rede. O CLI `windows` no Windows constrói apenas esse driver e mostra as capabilities que ele realmente declarou; os outros comandos seguem no simulador.
- A leitura de árvore agora falha fechada em `accessibility_traversal_failed`: uma falha da UI Automation ao obter filho/irmão não pode mais aparecer como fim normal de ramo ou observação completa.

| ID | Lacuna | Efeito | Responsável | Bloqueia |
|---|---|---|---|---|
| L-26 | Faltam testes de janela real em monitor único/múltiplo, DPI, app elevado, navegador, WPF, WinUI e Electron | a cobertura atual não demonstra comportamento em provedores e hardwares reais | Mantenedor + Codex | G0/G1 conforme suíte |
| L-27 | O CLI ainda não expõe `list`, `observe` e `guide` reais com HUD/consentimento local | evitar que uma ferramenta de desenvolvimento de leitura seja apresentada como produto | Codex | G0 |
| L-28 | Certificado de assinatura, identidade de release, bancada física, relato privado de vulnerabilidade, nome e revisão jurídica dependem de recurso ou decisão externa | não é possível afirmar distribuição pública, instalação para usuário final ou conformidade | Mantenedor | G3 |

O plano de fechamento, com evidência exigida e ordem, está em [docs/BLOQUEIOS-EXTERNOS-E-ACEITE.md](docs/BLOQUEIOS-EXTERNOS-E-ACEITE.md). Nenhuma dessas lacunas é resolvida por documentação.

## 6. Suítes do G0 e sessão com policy — 22 dez 2026

As seções anteriores foram mantidas. Evidência completa em [docs/G0-RELATORIO.md](docs/G0-RELATORIO.md). **O G0 continua aberto**, e as caixas da seção 3 só o mantenedor marca.

| ID | Situação nova | O que falta |
|---|---|---|
| L-01 | AV-POL-01 a AV-POL-07, AV-PLN-05, AV-PLN-06 e AV-PRI-05 executadas; AV-UIA-05 e AV-PRI-01 parciais | demais suítes |
| L-17 | nova bateria: 10.000 casos com dica falsa, 0 rebaixamento | aceite do mantenedor |
| L-18 | a policy já lê rótulo, papel, processo, texto, janela e dicionário | o driver ainda não fornece todos os sinais; bloqueia só G1 |
| L-26 | WPF e Edge testados | WinUI, Electron, outros navegadores, app elevado, DPI, vários monitores e Windows de uso comum |
| L-27 | `ossk-cli windows list`, `observe` e `guide` passam pela sessão e perguntam no terminal | HUD e consentimento por gesto físico |

A seção 5 atribui ao fim de ramo da UI Automation o comportamento de falha fechada. A primeira versão desse conserto recusaria toda leitura real; a corrigida está descrita no relatório.

| ID | Lacuna | Efeito | Responsável | Bloqueia |
|---|---|---|---|---|
| L-29 | Quem escreveu o código do G0 escreveu os testes | falta revisão independente | Codex ou outra pessoa | G0 |
| L-30 | Exclusão de aplicativo olha só o nome do executável | banco e senha em página de navegador não são barrados | Codex | G2 |

## 7. Assistente experimental com controle real — 23 dez 2026

As seções anteriores foram mantidas. O mantenedor pediu, em 22 dez 2026, uma versão instalável com voz e controle para usar no próprio computador, antes do fim dos gates. Ela está em [experimental/assistente](experimental/assistente/README.md), fora do workspace principal. **Nenhum gate foi fechado nem dispensado para o produto.**

| ID | Risco | Controle | Teste | Responsável | Bloqueia |
|---|---|---|---|---|---|
| L-31 | Clique ou texto no lugar errado, com efeito real | nova leitura do alvo, conferência da janela, Modo cuidadoso, parada por Esc, mouse ou tecla | `testes/windows.ps1` e `tests/agent.rs` | Mantenedor | distribuição |
| L-32 | Página ou programa tenta comandar o modelo | regras em código depois do modelo; envio, exclusão e instalação pedem gesto físico | `tests/agent.rs` | Mantenedor | distribuição |
| L-33 | Textos da janela da frente seguem para o provedor do plano | aviso na primeira abertura, ocultação de segredos reconhecidos, recusa em bancos reconhecidos | testes de `plan.rs` e `guard.rs`; cobertura parcial | Mantenedor | distribuição |
| L-34 | Instalador sem assinatura e modelo de voz baixado da internet | instalação por usuário, sem administrador; SHA-256 fixo no modelo | `tests/voz.rs` | Mantenedor | distribuição |
| L-35 | "Permitir sempre" libera um passo que depois passa a ter outro efeito, ou um site copia o título de outro | alcance por ação, controle, programa e, na web, título; exclusão e instalação fora; lista visível e removível; registro só por clique físico e cifrado para a conta | testes de `grants.rs`, `tests/agent.rs` e `testes/windows.ps1`; clique físico testado só em simulador | Mantenedor | distribuição |
| L-36 | Microfone sempre ligado capta terceiros ou vídeo: conversa vai para o provedor ou vira ação | aviso e confirmação na primeira ligação, botão laranja só com o dispositivo aberto, nada gravado, frase solta descartada, voz nunca permite, Modo cuidadoso | testes de `voice.rs`, `tests/agent.rs` e `tests/voz.rs`; o descarte de conversa pelo modelo não foi medido | Mantenedor | distribuição |
| L-37 | Retomar depois que a pessoa usou o mouse repete ou completa um passo no lugar errado | nova leitura da tela, conferência do alvo e aviso ao modelo de que o passo ficou pela metade; Esc duas vezes encerra | `tests/agent.rs` e simulador | Mantenedor | distribuição |
| L-38 | "Voz pelo ChatGPT" envia o som do microfone à OpenAI, inclusive de terceiros, e gasta o limite de voz do plano | aviso e confirmação próprios na primeira ligação, botão laranja, chamada fechada após 2,5 min sem fala, opção de voz local; nada gravado pelo programa; o tratamento feito pela OpenAI não foi auditado | `tests/chamada.rs` com servidor falso; sem medição com conta real | Mantenedor | distribuição |
| L-39 | A interface de voz do Codex é experimental: pode mudar, falhar ou iniciar um turno que ninguém pediu | conversa sem ferramentas, sandbox de leitura, turno interrompido, resposta falada ignorada, volta para a voz local com aviso | `tests/chamada.rs` (entrega fantasma) e testes de `codex.rs` | Mantenedor | distribuição |
| L-40 | Ação por trás acontece em janela que a pessoa não está vendo | alvo relido por identidade e nome antes de agir, mesmas regras e cartões, ponteiro quando à vista, dúvida entre janelas vira pergunta, "para" e Esc | `tests/por_tras.rs` e `tests/cenarios.rs` em Windows real; WhatsApp e segunda tela sem teste automático | Mantenedor | distribuição |
| L-41 | Rotina repete um passo quando a tela já é outra | alvo procurado na execução, para no primeiro passo que falha, permissões por passo, sem chamada ao modelo | testes de `routines.rs`, `tests/por_tras.rs` e `tests/cenarios.rs` | Mantenedor | distribuição |
| L-42 | Colar leva conteúdo privado da área de transferência ao lugar errado | texto lido só no pedido, nunca enviado à IA, cartão com conteúdo e destino, mesmas recusas de `digitar`, conteúdo marcado como secreto recusado, colar não envia | testes de `guard.rs`, `tests/por_tras.rs` e `tests/cenarios.rs`; WhatsApp real sem teste automático | Mantenedor | distribuição |
| L-43 | "Permitir sempre" agora existe também para apagar, instalar, terminal e botão sem nome: um erro do modelo ou um texto malicioso na tela pode repetir isso sem cartão | decisão do dono para uso pessoal; registro só por clique físico, por controle e programa (ou site), lista visível e removível, pagamento, senha e banco continuam recusados, "para" e Esc Esc; o risco restante é aceito, não eliminado | testes de `grants.rs` e `tests/por_tras.rs` | Mantenedor | distribuição |
| L-44 | A memória guarda textos digitados e nomes de conversas, e os reenvia ao provedor do plano nos pedidos seguintes | só 40 pedidos e 12 horas, arquivo cifrado pela conta do Windows, pedidos com senha ou cartão fora, "esqueça a conversa" apaga; conteúdo pessoal comum continua indo ao provedor | testes de `memory.rs` e `tests/por_tras.rs` | Mantenedor | distribuição |
| L-45 | A imagem da janela leva ao provedor tudo que está à vista, inclusive números que a lista de textos esconderia; texto malicioso na imagem pode enganar o modelo | cartão próprio por programa, janelas de banco e senhas fora, só a janela do pedido, arquivo apagado depois da resposta, clique em ponto sem nome pede cartão, regras de `guard.rs` valem para o controle que está no ponto | `tests/por_tras.rs`, `tests/chamada.rs`, `tests/cenarios.rs` | Mantenedor | distribuição |
| L-46 | "Permitir tudo" tira todos os cartões: erro do modelo, fala de terceiros ou texto malicioso na tela pode enviar ou apagar sem pergunta; a voz de outra pessoa pode autorizar um cartão | decisão do dono para uso pessoal; ligar só por mão física, desligar por voz ou clique, aviso permanente na barra, frases inteiras na autorização por voz, recusas de `guard.rs` valem sempre, Esc Esc; o risco restante é aceito | testes de `local.rs` e `guard.rs`; sem teste automático com voz real | Mantenedor | distribuição |
| L-47 | O Gemini grátis pode usar textos e imagens da tela para melhorar produtos, com revisão humana | só com chave dada pela pessoa, aviso ao guardar, chave cifrada e fora da linha de comando, uma conta por serviço | testes de `gemini.rs` com servidor local; serviço real não testado | Mantenedor | distribuição |
| L-48 | Com "Permitir tudo", o assistente entra em contas, usa qualquer tecla e lê páginas de banco e do governo; texto malicioso na tela pode levar a um envio ou a uma exclusão, e um botão de pagamento com nome incomum pode não ser reconhecido | decisão do dono para uso pessoal; pagamento só com clique físico por vez; senha, cartão e gerenciador de senhas fora; páginas sensíveis não vão a IA grátis | testes de `judge_free` em `guard.rs`, `tests/por_tras.rs` e `tests/cenarios.rs` | Mantenedor | distribuição |
| L-49 | A ação roda antes de a resposta da IA ou a frase da pessoa terminar | só partes inteiras; o que envia, apaga ou fecha espera o fim da frase; nova fala interrompe; mesmas barreiras em cada ação | testes de `Speech`, `ready` e do modelo lento em `tests/por_tras.rs` | Mantenedor | distribuição |
| L-50 | Groq e OpenRouter grátis recebem textos da tela, e provedores do OpenRouter podem usá-los | só com chave dada pela pessoa, aviso ao guardar, chave cifrada, só modelos sem preço | testes de `free.rs` com servidor local; serviço real não testado | Mantenedor | distribuição |
| L-51 | Um som parecido com estalo pode enviar uma mensagem; Tab apertado sem querer pode permitir um cartão | o estalo só vale depois de combinado, com mensagem escrita pelo assistente há menos de 10 minutos e sem tecla ou clique por perto; Tab não vale enquanto a pessoa digita nem para pagamento | testes de `Snaps` em `voice.rs` com som sintético e de rascunho em `tests/por_tras.rs`; estalo real não testado | Mantenedor | distribuição |
| L-52 | Uma tabela colada cobre o que estava nas células e pode trazer fórmula que sai da planilha | cartão próprio, lista de fórmulas recusadas, "desfazer" do programa | testes de `plan.rs`; Excel e Google Planilhas reais não testados | Mantenedor | distribuição |
| L-53 | Uma regra guardada para sempre poderia vir de um texto de página, e não da pessoa | a regra só entra se a fala do pedido tem palavras de regra; aparece em Ajustes, tem lista e exclusão por voz; nunca muda as permissões | `tests/lista.rs` (`only_the_person_makes_a_rule`) | Mantenedor | distribuição |
| L-54 | `repetir` exclui muitos itens de uma vez, inclusive os que a pessoa não queria | só controles de nome idêntico, limite de 200, cada clique julgado, parada por voz e Esc, para se a lista não diminuir; pagamento segue com clique próprio | `tests/lista.rs`; loja real não testada | Mantenedor | distribuição |
| L-55 | O fechamento automático de pop-up pode apertar um "Fechar" que não é de pop-up | só com regra da pessoa, só depois de abrir ou recarregar página, até 3 cliques em 6 s, nomes de uma lista fechada | `src/local.rs`, `tests/lista.rs`, `tests/cenarios.rs` seção 15 | Mantenedor | distribuição |
| L-56 | Planilha da pessoa lida do disco pode ter dado pessoal, que vai à IA | só as linhas que batem com a busca, até 80; mesmas permissões da janela; o original não é gravado | testes de `src/sheet.rs` | Mantenedor | distribuição |
| L-57 | CPF, telefone ou cartão ditado ficava escrito na conversa e na memória | sequência de 10 dígitos ou mais vira "[número ocultado]" no registro e na memória; vai inteira só ao pedido em curso | teste de `src/local.rs` | Mantenedor | distribuição |
| L-58 | Quem tiver o celular ou a chave do bot do Telegram pode comandar o computador; pedidos e respostas passam pelo Telegram | aviso e clique antes de conectar, código de uso único com 5 tentativas, uma só conversa privada, chave cifrada, pagamento com clique físico, "desconecte o celular" | `src/phone.rs`; Telegram real não testado | Mantenedor | distribuição |
| L-59 | O histórico guarda imagens da tela por 7 dias no computador | sem imagem de banco, governo ou senhas; textos com número longo ocultado; "apague o histórico" | `tests/cenarios.rs` seção 16 | Mantenedor | distribuição |
| L-60 | Um atalho aprendido pode repetir algo na tela errada | só passos sem cartão, controle único com mesmo papel, nome e programa; falha volta à IA e apaga o atalho; reclamação apaga | `src/learn.rs`, `tests/lista.rs` | Mantenedor | distribuição |
| L-61 | Dado pessoal guardado poderia ir à IA | a IA recebe só o nome; valor trocado aqui e retirado dos campos lidos; senha, código e cartão recusados | `tests/lista.rs` (`data_of_the_person_never_goes_to_the_model`) | Mantenedor | distribuição |
| L-62 | Um instalador falso em Downloads poderia ser aberto por "atualize" | clique da pessoa, "não" como padrão e aviso; sem assinatura não há prova de origem | sem teste automático | Mantenedor | distribuição |
| L-63 | Um pedido com hora marcada roda sem a pessoa por perto | mesmas permissões e cartões; até 50; lista e cancelamento por voz; vale só com o programa aberto | `src/extras.rs` | Mantenedor | distribuição |
| L-64 | A extensão lê e move qualquer página do Chrome; outro programa poderia tentar usá-la | só responde ao programa registrado para o seu identificador; ponte e assistente conferem o executável do outro lado; pipe só deste usuário e deste computador; sem rede; regras e cartões iguais | `testes/extensao.py`, `tests/extensao.rs` | Mantenedor | distribuição |
| L-65 | Um valor de senha, código ou cartão poderia sair da página | o valor nunca é devolvido; senha vira campo protegido; quadros de verificação humana ficam de fora | `testes/extensao.py` ("senha e código não saem") | Mantenedor | distribuição |
| L-66 | Carregada sem a loja, a extensão exige o modo do desenvolvedor e não tem revisão do Google | instalação só pela mão da pessoa, código aberto na pasta, sem código remoto | sem teste automático | Mantenedor | distribuição |
| L-67 | Um pedido reconhecido sem IA pode fazer outra coisa do que a pessoa quis | só frases inteiras, passos julgados por `guard.rs`, arquivos com desfazer, sem apagar nada | `easy::tests`, `tests/lista.rs`, `tests/extensao.rs` | Mantenedor | uso real |
| L-68 | "Instalar e entrar" baixa e executa o instalador da OpenAI, da Anthropic ou da xAI | só endereços oficiais fixos, depois de um "sim", em janela visível | `connect::tests` confere os endereços; o download não tem teste automático | Mantenedor | distribuição |
| L-69 | O Grok Build é uma ferramenta de programação e poderia agir no computador | pasta vazia, ferramentas negadas uma a uma, uma volta só, configurações de fora desligadas | `grok::tests`, com um substituto; sem teste com a conta real | Mantenedor | uso real |
| L-70 | Uma chave grátis com cartão cadastrado no site poderia gerar cobrança | aviso no painel e no LEIA-ME; só modelos sem preço no OpenRouter | sem teste automático: depende da conta da pessoa | Mantenedor | distribuição |
| L-71 | O som do microfone, com a voz de terceiros, vai para um serviço grátis (Groq ou Google) que pode guardar o que recebe | aviso com confirmação antes de ligar; pausar o serviço devolve a voz ao computador; o som não é gravado aqui | `cloud::tests::a_limit_passes_to_the_next_and_the_connection_stays` cobre a pausa; a confirmação foi conferida à mão | Mantenedor | distribuição |
