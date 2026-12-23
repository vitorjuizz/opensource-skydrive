# Triagem de lacunas — Codex, Claude e Muse

Este documento **complementa** o repertório atual. Nenhum arquivo, decisão ou escopo anterior é removido.

## Leitura do estado atual

O projeto já possui: mapa de referências, arquitetura-alvo, contratos conceituais, modelo de ameaça, plano de auditoria e dossiê open source.

Ainda faltam seis blocos para sair de “pesquisa bem documentada” e virar “projeto construível”:

1. Contratos executáveis (schemas, erros, eventos e capability matrix).
2. PoC local controlada para provar captura, UI Automation e stop.
3. Plano de UX: sessão, voz, consentimento, fallback e recuperação.
4. Especificação de privacidade/operação: retenção, providers, custo e updates.
5. Suíte de testes/fixtures/reprodução com critérios quantitativos.
6. Estrutura de repositório, CI, licença e contribuição.

A divisão abaixo evita trabalho duplicado: Codex define e implementa a base técnica; Claude fecha governança, segurança e qualidade; Muse projeta a experiência humana e a linguagem do produto.

---

## Tarefa 1 — Codex: fundação técnica e PoC Windows

**Objetivo:** transformar a arquitetura em um núcleo testável sem ainda criar um agente autônomo completo.

### Entregáveis

- Criar workspace Rust com módulos:
  - `core-types`: Observation, ActionProposal, ActionResult, Capability, ApprovalRequest.
  - `policy`: risco, allow/deny, limites, stale context e idempotência.
  - `driver-api`: traits para captura, janela, acessibilidade e input.
  - `simulator`: driver fake e fixtures determinísticas.
  - `cli`: comandos `doctor`, `observe`, `guide`, `stop` e `self-check`.
- Definir JSON Schema versionado para eventos e erros.
- Implementar primeiro driver **Windows-only** em modo seguro:
  - listar janelas;
  - observar janela selecionada;
  - enumerar controles via UI Automation;
  - destacar alvo em HUD ou modo guide;
  - nenhuma ação de click/type no primeiro corte.
- Implementar stop e takeover como contrato, mesmo no driver fake.
- Criar testes para schema, stale observation, limite de passos e recusa de risco.

### Critérios de aceite

- `cargo test` sem provider, rede ou tela real.
- `doctor --json` declara capabilities e permissões ausentes.
- `guide` encontra e anota um controle UIA sem mutar a aplicação.
- Chamada de ação consequencial retorna `blocked` por policy.
- Todo evento tem `session_id`, `action_id` e `correlation_id`.

### Não fazer

- Não integrar modelo comercial ainda.
- Não injetar teclado/mouse real.
- Não abrir porta de rede por padrão.
- Não copiar código GPL para o core.

---

## Tarefa 2 — Claude: governança, segurança e avaliação

**Objetivo:** converter os princípios atuais em regras verificáveis de produto e segurança.

### Entregáveis

- Criar uma **policy matrix** completa:
  - classes de ação;
  - sinais de risco;
  - aprovação exigida;
  - origem permitida;
  - escopo e expiração;
  - comportamento em falha.
- Especificar aprovação local:
  - conteúdo da tela de consentimento;
  - token de uso único;
  - timeout;
  - invalidação por mudança de foco/alvo;
  - proibição de aprovação por MCP, API, voz ambígua ou input sintético.
- Criar modelo de privacidade operacional:
  - dados por categoria D0–D3;
  - retenção padrão;
  - redaction;
  - provider remoto/local;
  - logs, exportação e exclusão.
- Criar plano de avaliação:
  - benchmark de UIA, visão, fresh context, takeover, prompt injection e privacidade;
  - métricas, limiares e regressões bloqueantes;
  - fixtures sem dados pessoais.
- Fazer auditoria inicial de licença/origem dos cinco repositórios prioritários:
  DeskDive, iCode Dive, OpenSkydive, NanoSkydive e Fast urPal.

### Critérios de aceite

- Qualquer ação pode ser classificada sem depender da palavra “risco” enviada pelo modelo.
- Cada ameaça do MODELO-DE-AMEACA.md tem controle, teste e dono.
- A matriz indica explicitamente o que é bloqueado, o que pede confirmação e o que é permitido.
- Auditoria separa “pode estudar” de “pode incorporar”.
- Nenhum teste depende de screenshot real, conta, cookie ou chave secreta.

### Não fazer

- Não transformar modelo em autoridade de segurança.
- Não prometer conformidade jurídica/regulatória sem revisão especializada.
- Não escolher licença final do projeto sem decisão do proprietário.

---

## Tarefa 3 — Muse: UX, produto e experiência humana

**Objetivo:** definir uma experiência clara, calma e confiável para alguém controlar e acompanhar o agente.

### Entregáveis

- Criar fluxos de produto para:
  - primeira execução e pedido de permissões;
  - tarefa por texto;
  - tarefa por voz;
  - modo guide (“mostre, não clique”);
  - execução com aprovação;
  - takeover do usuário;
  - pausa, erro, retomada e relatório final.
- Definir HUD:
  - estado atual: ouvindo, observando, planejando, aguardando aprovação, agindo, verificando, pausado;
  - botão Stop sempre visível;
  - legenda curta de “o que vai fazer agora”;
  - indicação clara do app/janela sendo controlado;
  - diferenciação visual entre leitura, escrita reversível e ação consequencial.
- Definir card de aprovação:
  - ação, alvo, consequência, origem/contexto e prazo;
  - opções Permitir uma vez / Negar;
  - sem linguagem técnica desnecessária;
  - acessível por teclado e leitor de tela.
- Criar linguagem e microcopy em português brasileiro.
- Criar protótipo navegável ou wireframes de baixa fidelidade e um guia de acessibilidade.

### Critérios de aceite

- Um usuário entende em menos de 5 segundos: o que o agente vê, o que fará e como pará-lo.
- O card deixa evidente quando uma ação envia, apaga, instala ou compra.
- O HUD não cobre o alvo nem rouba foco.
- Fluxos funcionam com escala alta, leitor de tela, teclado e redução de movimento.
- Voz e texto compartilham o mesmo estado de sessão; não criam tarefas duplicadas.

### Não fazer

- Não imitar a identidade visual, nome ou assets de Skydive/ChatGPT.
- Não esconder a atividade do agente em segundo plano.
- Não usar confirmação com linguagem manipulativa ou vaga.

---

## Complemento de 22 dez 2026: sem pagamento, planos existentes

- **Codex:** seguir a rota A de [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md) (servidor MCP para Claude Code e Codex oficiais), sem adaptador por chave de API; `purchase` bloqueado em qualquer condição.
- **Claude:** manter as regras de provedores atualizadas e fechar as lacunas L-11 e L-15.
- **Muse:** trocar a indicação de custo por cota do plano; desenhar o estado "limite do plano atingido"; não criar tela de login de provedor nem cartão de compra.

---

## Dependências entre tarefas

| Entrega | Dono | Desbloqueia |
|---|---|---|
| Schemas e driver API | Codex | fixtures, HUD e policy integrada |
| Matriz de policy e aprovação | Claude | implementação segura de ações |
| Estados/HUD/consentimento | Muse | integração visual e testes de usabilidade |
| Driver guide-only | Codex | protótipo Muse sem mutação |
| Plano de benchmarks | Claude | CI e critérios para liberar input real |

## Ordem recomendada

1. Codex entrega tipos, simulator e guide-only.
2. Claude fecha policy matrix e casos de teste antes de qualquer input real.
3. Muse desenha em cima dos estados reais emitidos pelo core.
4. Codex integra HUD/policy no driver somente após os critérios de Claude.
5. Nova revisão conjunta libera ou recusa o Marco 1.

## Definition of Done conjunta

A primeira versão só avança quando consegue observar uma janela no Windows, apontar um controle via UI Automation, explicar o que encontrou, ser interrompida imediatamente e provar em testes que nenhuma ação de alto risco pode passar sem aprovação local.
