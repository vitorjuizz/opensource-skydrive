# Repertório de produto — agentes pessoais e computer use

Atualizado em 22 de dezembro de 2026. Base de construção: fontes oficiais e READMEs dos projetos. Cada item distingue **fato verificado**, **padrão de produto aproveitável** e **limite**. Não é autorização para copiar marca, código, interface ou comportamento proprietário.

## Taxonomia que orienta o projeto

| Categoria | Onde o agente executa | O que deve ser construído |
|---|---|---|
| Controle direto | máquina do usuário | daemon nativo, captura, acessibilidade, input e HUD |
| Sandbox/seção paralela | VM, sessão do SO ou janela isolada | isolamento, preview e autorização por app/pasta |
| Agente persistente | computador em nuvem | tarefas, memória, gatilhos, conectores e pausa para aprovação |
| Automação de apps | APIs/App Intents/MCP | conectores com escopo mínimo, auditoria e revogação |

## Controle de computador/tela

### 1. Skydive — OpenAI

- **Verificado:** controla aplicativos por voz ou texto, vê o desktop continuamente, clica, digita, navega e mostra anotações sobre a tela. A arquitetura divulgada substitui o ciclo de screenshot por stream contínuo de vídeo e áudio; atualmente está no app desktop de Mac e Windows.
- **Interação:** o usuário pode orientar enquanto observa. Mouse recupera controle; `Esc` duas vezes encerra. Permissões incluem gravação de tela, acessibilidade/controle e microfone.
- **O que aprender:** latência é produto. Usar fluxo contínuo, HUD não intrusivo, interrupção instantânea, voz+texto sem trocar de modo e feedback visual de intenção antes/durante a ação.
- **Limite para clone:** modelo, protocolo realtime, distribuição e UX são proprietários. A equivalência vem do pipeline captura → contexto → decisão → executor → verificação, não de copiar o aplicativo.

### 2. Gemini Computer Use — Google

- **Verificado:** no app Gemini para Mac, automatiza arquivos locais, apps desktop e web por clique, digitação e menus. Executa numa janela isolada em segundo plano com preview; tela e cursor principais ficam livres. Usuário define apps permitidos, vê o progresso e aprova ações relevantes.
- **Disponibilidade declarada:** inglês nos EUA, Mac Apple Silicon com macOS Sequoia 15+ e planos Google AI elegíveis; portanto não é base para promessa multiplataforma.
- **O que aprender:** a separação de sessão é uma alternativa forte ao sequestro do cursor. O nosso projeto deve oferecer os dois modos: `foreground` (controle visível) e `isolated` quando o SO permitir.
- **Limite:** isolamento real depende do SO; não simular em Windows/Linux com permissões amplas e chamar de sandbox.

### 3. Claude Computer Use — Anthropic

- **Verificado:** capacidade exposta por API: o modelo recebe screenshot e emite mouse, teclado e captura de tela. A geração atual de Claude também anuncia operação de sites e apps desktop.
- **Ponto técnico:** é uma primitiva de modelo/API, não um executor completo. Quem integra fornece VM/desktop, loop, permissões, observabilidade, validação e tratamento de falhas.
- **O que aprender:** separar `planner/model` do `harness`. Nosso daemon nunca deve depender de um único provider; o provider só sugere ações estruturadas.
- **Limite:** screenshot-loop puro é mais simples, porém normalmente mais lento e mais sujeito a contexto defasado que fluxo incremental.

### 4. Copilot Actions — Microsoft

- **Verificado:** preview para Windows Insiders/Copilot Labs. Opera em Agent Workspace: sessão Windows separada, com acesso concedido a apps/arquivos e execução em paralelo à sessão do usuário. Pastas comuns podem ser concedidas e o recurso começa desligado.
- **O que aprender:** identidade de agente e workspace do SO são superiores a um processo comum com todas as permissões. Modelar perfis de execução e pastas permitidas desde o MVP.
- **Limite:** preview e API do SO em evolução; não tratar como disponibilidade geral.

### 5. Copilot Studio Computer Use — Microsoft

- **Verificado:** ferramenta empresarial para agentes com orquestração generativa; opera apps Windows e páginas via mouse/teclado virtuais, inclusive quando não há API. Configura modelo, instruções e computador alvo.
- **Padrão útil:** computer use deve ser uma ferramenta do agente, não o agente inteiro. O workflow continua tendo regras, dados empresariais, conectores e governança.
- **Limite:** foco em ambiente corporativo e cobrança/consumo por execução; não é um produto pessoal local-first.

### 6. Muse — Meta

- **Verificado:** agente pessoal disponível no Brasil em português, iOS, Android, web e WhatsApp; integra parceiros e, segundo a Meta, oferece registro de ações, permissões e próximos passos. Para e-mail/compra, apresenta a ação e aguarda aprovação; permissões menos sensíveis podem ter duração configurável.
- **O que aprender:** memória útil precisa ser transparente: mostrar plano, ações realizadas, permissões concedidas, fonte do contexto e validade da autorização.
- **Limite:** integrações comerciais/parceiros não se traduzem em controle universal de desktop.

### 7. Perplexity Personal Computer

- **Verificado:** versões oficiais para Mac e Windows focam em arquivos locais, apps nativos, voz, navegador Comet e orquestração de múltiplos modelos. No Mac, a oferta descreve execução 24/7 em Mac mini e autorização no dispositivo; no Windows, escopo de pastas e controles de TI.
- **O que aprender:** separar orquestrador de subagentes e usar permissões por pasta/app. É a referência mais clara para “tarefas longas locais” sem reduzir tudo a controle de cursor.
- **Limite:** execução contínua exige consumo, energia, retenção e controles de sessão melhores que um chat comum.

### 8. Siri AI — Apple

- **Verificado:** beta em sistemas Apple compatíveis; entende contexto pessoal, conteúdo na tela e ações de apps por App Intents. A Apple diz que os desenvolvedores podem expor ações próprias e que vários apps Apple já receberam suporte.
- **O que aprender:** preferir ação semântica/API quando o app expõe intenção; usar visão+mouse apenas como fallback. Isso aumenta confiabilidade e reduz risco.
- **Limite:** não equivale a controle livre de qualquer app/tela; depende de plataforma, App Intents e região/idioma.

## Agentes pessoais persistentes

### 9. ChatGPT dots — OpenAI

- **Verificado:** agente persistente com computador e navegador em nuvem próprios, memória/contexto para responsabilidade contínua, apps conectados e tarefas que seguem em andamento entre conversas. Pode usar computador local quando habilitado. Cada tarefa mantém conversa própria.
- **O que aprender:** separar memória do agente, memória de tarefa e memória de preferência; manter cada execução rastreável e isolada. Um “agente pessoal” precisa de agenda de trabalho, estados e handoffs, não só chat.
- **Limite:** sessão/navegador cloud não herda automaticamente contas do dispositivo; sign-in e confirmações precisam de handoff explícito.

### 10. Claude Duet — Anthropic

- **Verificado:** agente proativo de trabalho que cria briefing, prepara reuniões, pesquisa apps conectados e produz drafts/documentos para revisão. Conecta email, agenda, arquivos, chat e outros serviços; ações como pagamento e envio sensível pedem confirmação. Algumas tarefas agendadas podem ter regras diferentes de confirmação.
- **O que aprender:** “proatividade” requer configuração de autonomia por tarefa: gatilho, fontes permitidas, ação permitida, janela de validade e regra de escalonamento.
- **Risco explícito:** a própria documentação alerta para instruções maliciosas em e-mails/páginas. Conteúdo externo nunca pode virar comando confiável.

### 11. Gemini Agent / Spark — Google

- **Verificado:** Gemini Agent é apresentado como conversa contínua e proativa; pode monitorar ofertas, usar Google Pay quando elegível, ligar para empresas sob direção do usuário e conectar Mensagens em beta. Spark é descrito como agente cloud 24/7 integrado ao Workspace, com tarefas recorrentes/gatilhos.
- **O que aprender:** projetar uma máquina de estados de tarefa com `observando → planejando → aguardando aprovação → executando → verificando → concluído/falhou`; nunca usar automação contínua sem checkpoints.
- **Limite:** ligações, compra e acesso a mensagens são capacidades altamente reguladas e por região; fora do MVP.

### 12. Copilot Autopilot / Scout — Microsoft

- **Verificado:** Scout foi apresentado como agente sempre ativo e depois enquadrado como Autopilot: identidade, memória, computador e workspace próprios dentro do tenant; atua em Teams, Outlook, chats, canais e documentos, com permissões, auditoria e governança.
- **O que aprender:** adotar identidade de serviço/agent identity quando houver ambiente organizacional; não usar credenciais pessoais do usuário como atalho. Auditoria e boundaries devem ser nativas.
- **Limite:** modelo corporativo M365, não uma base local universal.

### 13. Grok Bot — xAI

- **Verificado:** a tabela oficial da xAI inclui Grok Bot no plano SuperGrok (US$ 30/mês), junto com conectores; há status separado para desktop.
- **O que aprender:** produto persistente precisa comunicar limite, preço, cota e consumo por tarefa desde a interface.
- **Limite:** detalhes técnicos de computador em nuvem e controles não foram suficientemente publicados para virar requisito.

### 14. Perplexity Computer

- **Verificado:** o Personal Computer local trabalha com arquivos/apps e o posicionamento do Computer inclui orquestração de modelos e agentes para tarefas longas. O produto declara sandbox, autorização no dispositivo e controles por pasta/app.
- **O que aprender:** abordagem híbrida: plano/coordenação de alto nível + execução local com capability tokens curtos.

### 15. Alexa+ — Amazon

- **Verificado:** Alexa+ atua em casa, eventos familiares, reservas e compras; Alexa for Shopping reúne histórico/conta Amazon, pesquisa, comparação, rastreio de preço, carrinho e compras rotineiras, inclusive em superfícies Amazon.
- **O que aprender:** automação de compra deve ter preferência explícita (marca, orçamento, prazo, endereço) e um limite de gasto duro, além de aprovação final.
- **Limite:** vertical fechado de varejo/casa; não é um framework desktop geral.

## Open source: referência aprofundada para implementação

| Projeto | Arquitetura/capacidade confirmada | Licença / orientação |
|---|---|---|
| DeskDive | Rust, daemon local de escritor único, TUI/CLI/MCP/HUD, backends X11/Wayland/macOS/Windows, roteador de Speech/Brain/Decide/Motor/Verify, takeover físico e confirmação local | MIT OR Apache-2.0; principal referência arquitetural |
| OpenSkydive (aninstein) | Mac, MCP+CLI, VLM local/opcional, HUD, apontar antes de clicar, verificação de resultado | GPL-3.0; estudar isoladamente, não incorporar ao núcleo permissivo |
| iCode Dive | Electron fino + sidecar Go, janela ativa apenas, aprovação ancorada no alvo, política fora do modelo, journal JSONL e replay sem execução, bridge para coding agents | Apache-2.0; excelente referência de contrato de aprovação/auditoria |
| Fast urPal | Windows, Gemini Live, UI Automation antes de visão, mantém mouse do usuário quando possível, dois agentes em paralelo, confirmação de ações irreversíveis | GPL-3.0; adotar a ideia UIA-first, reimplementar |
| Open Skydive Valen | aprovação de cliques e projeto multiplataforma | upstream e licença precisam auditoria antes de uso |
| NanoSkydive | implementação pequena para estudar o menor loop viável | código de referência, não base de produção sem auditoria |
| Benson | voz local-first | usar para estudar pipeline offline, validar licença e dependências |
| Cloudglide | app Mac com polimento nativo | referência de UX macOS, validar licença |
| open-skydive Rust | Rust + MCP | comparar desenho de servidor/ferramentas, validar licença |
| RoomKit OSKV | revisão por gesto em múltiplas plataformas | referência de revisão humana, validar licença |
| openSkydive ThinkFlowLab | provider-agnostic | referência de adapter de modelos, validar upstream |
| Freefall / colonelpanic8 | variantes e espelhos | identificar repositório original e licença antes de considerar |

## Decisões consolidadas para OpenSource SkyDrive

1. **Core Rust permissivo**, UI Tauri e interfaces MCP/CLI locais.
2. **Backend de acessibilidade primeiro:** UIA/AX/AT-SPI descrevem elemento, função e retângulo; VLM é fallback para canvas, game e UI sem árvore.
3. **Vídeo/frames incrementais quando há voz ativa**; snapshot/diff quando tarefa é textual e de baixa velocidade.
4. **Política determinística fora do modelo:** modelo não aprova compra, envio, exclusão, instalação, credencial, acesso a arquivo fora de escopo ou mudança de permissão.
5. **Confirmação local de uso único:** token efêmero vinculado à ação, ao alvo, ao contexto visual e ao prazo; rede/MCP jamais pode forçar aprovação.
6. **Dois modos de execução:** visível, com cursor/HUD; e isolado, apenas em SOs que suportem sessão realmente segregada.
7. **Audit log local e replay seguro:** JSONL + hash de artefatos; replay nunca reinjeta input.
8. **MVP não inclui:** ligação para empresas, compras autônomas, envio de mensagens sem aprovação, captura integral contínua sem indicador e acesso amplo de pastas.

## Backlog de pesquisa antes de escrever código reutilizado

- Registrar URL upstream, tag/commit, licença, NOTICE, dependências e SBOM por componente.
- Fazer teste de precisão UIA versus visão em 20 interfaces reais.
- Criar benchmark de interrupção humana, multi-monitor/DPI e confirmação impossível de burlar.
- Revisar privacidade de cada provider: imagem, áudio, retenção, treinamento e região.
- Implementar threat model para prompt injection visual, DOM malicioso, janelas sobrepostas e troca de foco.
