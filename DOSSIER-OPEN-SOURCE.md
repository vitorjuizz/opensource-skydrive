# Dossiê de engenharia — implementações open source

Critério: cada projeto é avaliado como **referência técnica**, não como dependência automática. “Reutilizável” só significa que pode entrar em análise de licença, segurança, maturidade e compatibilidade antes de qualquer código ser trazido.

## Método de leitura

Para cada repositório, registrar: upstream, tag/commit, licença, árvore, processo residente, IPC/protocolo, captura, input, modelo, política, persistência, teste e plataforma. Fork/espelho sem upstream comprovado é marcado como não confiável.

## 1. DeskDive — referência do núcleo multiplataforma

**Fonte analisada:** `lymvista/DeskDive`, `docs/architecture.md`, `Cargo.toml`, README e arquivos de licença.

| Dimensão | Evidência arquitetural | Conclusão para o nosso projeto |
|---|---|---|
| Linguagem | Rust/Cargo | Rust é adequado para daemon, drivers e distribuição multiplataforma |
| Processo | daemon residente com `DesktopClaim` single-writer | adotar uma única autoridade por desktop; evita dois agentes clicando simultaneamente |
| IPC | Unix socket 0700 / Named Pipe restrito ao SID | IPC local autenticado é requisito, nunca porta HTTP exposta por padrão |
| Segurança | `Owner`, `Authority`, `Gate`, `Motion`; takeover e confirmação local | separar autorização, aprovação e injeção de input em módulos distintos |
| Inferência | Speech, Brain, Decide, Motor, Verify | provider router por papel, não “um modelo faz tudo” |
| SO | X11, Wayland, macOS e Windows sob trait comum | capability matrix por backend, sem prometer paridade falsa |
| Interfaces | CLI, TUI, MCP, ACP, HUD/tray | todos os pontos de entrada devem chamar o mesmo daemon |
| Licença | MIT ou Apache-2.0 | candidato permissivo; revisar NOTICE/dependências antes de reutilizar |

**Estrutura inferida do código:** `src/daemon`, `src/control`, `src/models`, `src/desktop`, `src/overlay`, `src/tray`, `src/connect`, `src/cli`, `src/tui`, `engine/`.

**Padrões a adotar:** driver com capabilities explícitas; só o daemon escreve no desktop; telas limpas para o modelo, HUD separado; confirmação impossível de originar por cliente MCP.

**Pontos que não copiamos cegamente:** detalhes de APIs de plataforma, configurações de provider e dependências transitivas precisam SBOM e análise de manutenção.

## 2. iCode Dive — referência de sessão realtime e auditoria

**Fonte analisada:** `icodehq/icode-dive`, `docs/architecture.md`, README e LICENSE Apache-2.0.

```text
Electron (UI isolada) ── JSON-RPC 2.0 / NDJSON ── Go sidecar
                                                     ├─ live/session manager
                                                     ├─ adapters Gemini Live / Qwen
                                                     ├─ tool bridge
                                                     ├─ policy + approval broker
                                                     ├─ desktop bridge
                                                     └─ journal JSONL + frames
```

| Aspecto | Como funciona | Decisão |
|---|---|---|
| UI | Electron é casca; renderer não abre sessão nem executa ferramentas | manter UI sem privilégio e core separado |
| Protocolo | contrato Go gera tipos TypeScript | um contrato fonte única deve gerar clientes/UI |
| Captura | janela ativa e superfícies próprias excluídas | reduzir exposição e evitar HUD no contexto visual |
| Freshness | elemento é reavaliado; alvo espacial compara pixels antes do dispatch | obrigatório antes de todo input |
| Política | `dry-run`, `review`, `auto`, limites e loop guards | modo não é decisão do modelo; é uma regra do daemon |
| Aprovação | Confirm Pill no alvo, uso único, timeout/negação | implementar equivalente local com token contextual |
| Histórico | `run.json`, `journal.jsonl`, frames; replay só renderiza | auditar sem criar um botão perigoso de “reexecutar” |

**Inovação que vale preservar:** o *handoff* para coding agents é uma ferramenta diferente de controlar o desktop. Ele cria prompt + evidência visual estruturada, espera consentimento e entrega ao agente de código. Essa divisão deve existir no OpenSource SkyDrive.

## 3. OpenSkydive (aninstein) — referência MCP + CLI + verificação

**Fonte analisada:** `aninstein/openskydive`, README e documentação de arquitetura.

- Atua como executor para Codex/Claude Code via MCP e CLI, não como substituto obrigatório do agente planejador.
- Tem modos de operação como guiar/apontar antes de clicar e fluxo de verificação após a ação.
- Pode usar VLM local e separa o executor nativo de um host agente.
- Declara logs locais e requer permissões de captura/acessibilidade no Mac.

**Arquitetura a extrair:** MCP deve chamar ferramentas pequenas e observáveis; a sessão deve permitir `guide` sem mutação. Modelo local é escolha de rota, não produto paralelo.

**Licença:** GPL-3.0. Não misturar seu código ao core permissivo. Pode inspirar especificação e testes; qualquer reutilização exige produto/licença compatíveis e attribution/obrigações completas.

## 4. NanoSkydive — referência do loop mínimo e benchmark

**Fonte analisada:** `TianyuCodings/NanoSkydive`, `nano.py`, `desktop.py`, README e LICENSE MIT.

```text
Environment.observe() -> JPEG -> modelo decisor em streaming -> linhas de ação -> Environment.act()
                                  ↑                                  |
                                  └---- modelo instrutor / novo frame--┘
```

| Ganho | Limite | Uso no projeto |
|---|---|---|
| interface `observe/act` muito pequena | não oferece a proteção/IPC/maturidade de um produto completo | criar simulador e benchmark com esta filosofia |
| ações são despachadas quando chegam no streaming | streaming pode agir cedo demais sem gate | stream só alimenta `ActionProposal`, nunca executor direto |
| ambientes desktop, browser, robô e playground | desempenho medido em cenário próprio não generaliza | adotar benchmarks determinísticos e ground truth |
| Xvfb privado no Linux | não resolve Wayland/desktop real | usar para CI/eval, não anunciar como suporte universal |

**Conclusão:** é a melhor referência para uma prova de conceito e test harness; DeskDive/iCode Dive são melhores referências para o produto seguro.

## 5. Fast urPal — referência UIA-first e concorrência visível

**Fonte analisada:** `Sh1fuIs/urPal`, README e LICENSE GPL-3.0.

- Prioriza dados de UI Automation (nome, tipo e posição) antes de cair para visão; portanto consegue ativar muitos controles sem tomar o cursor.
- Mantém escopo na janela controlada, oferece dois agentes em paralelo e bloqueia envio/compra/delete em card de confirmação.
- Usa Gemini Live, tem estado de voz contínua e mostra cada passo em HUD.

**Extração arquitetural:** criar `SemanticActuator` com padrões de acessibilidade (invoke, toggle, value, selection) e `PointerActuator` como fallback. Concorrência só é permitida se cada sessão possuir uma janela/desktop isolado e não houver disputa de foco.

**Licença:** GPL-3.0; ideia e especificação aproveitáveis, código não entra no núcleo permissivo.

## 6. open-skydive (Rust/MCP) — referência de empacotamento Rust

**Fonte analisada:** `Rikinshah787/open-skydive`, raiz Cargo, README, diretórios `src`, `bench`, `examples`, `skills` e licenças MIT/Apache-2.0.

- Estrutura Rust com benchmark, exemplos e skill/integração de agentes no próprio repositório.
- A dupla MIT/Apache reduz atrito jurídico, mas não dispensa origin tracking por arquivo e auditoria de crates.
- É candidato para estudar layout de release, CLI, examples e benchmark; não para escolher arquitetura antes de comparar a maturidade do daemon com DeskDive.

## 7. Demais projetos localizados: fila de auditoria

> **Atualização de 22 dez 2026:** todos os upstreams abaixo já foram localizados, com commit e licença, no [MAPA.md](MAPA.md). Falta a auditoria de código. O item 3 deste dossiê trata de `aninstein/openskydive`, que não é o projeto de Anil Matcha.

| Projeto | Estado atual | Próxima coleta exigida |
|---|---|---|
| Freefall | referência popular, há múltiplos repositórios/espelhos | confirmar upstream original, licença, árvore e histórico |
| Open Skydive Valen | localizado | LICENSE, árvore, approval path, releases e CI |
| Benson | localizado | pipeline STT/TTS local, permissões e licença |
| Cloudglide | localizado | stack macOS, persistência e licença |
| RoomKit OSKV | localizado | modelo de revisão por gesto, plataforma e licença |
| ThinkFlowLab openSkydive | localizado/espelho | confirmar origem e provider abstraction |
| colonelpanic8 Freefall | há espelhos | nunca usar sem upstream verificável |
| localdive/TipTour/Doppio/etc. | fonte exata pendente | localizar fonte oficial antes de fazer inferência de código |

## 8. Matriz de seleção de referência

| Necessidade nossa | Projeto de maior valor | Por quê |
|---|---|---|
| Daemon seguro multiplataforma | DeskDive | IPC, single writer, drivers e gates |
| Voz realtime + audit trail | iCode Dive | sidecar, policy, approval e journal |
| MCP/CLI com host agent | OpenSkydive | executor separado do planejador |
| PoC/eval rápido | NanoSkydive | loop mínimo, ambientes e medições |
| Ação sem mover mouse | Fast urPal | UIA-first e fallback visual |

## 9. Registro de decisão: o que vamos construir do zero

1. Contratos de `Observation`, `ActionProposal`, `ActionResult` e `ApprovalToken`.
2. Daemon single-writer e IPC com autorização do usuário local.
3. Policy engine determinística e classificador auxiliar sem poder de liberar risco.
4. UIA/AX resolver + revalidação + verifier pós-ação.
5. Journal hashado, retenção controlada e replay só visual.
6. Test harness com playground, mocks de driver e testes de takeover/approval.

Isso preserva a arquitetura vencedora sem criar dependência técnica, jurídica ou de segurança de um clone específico.
