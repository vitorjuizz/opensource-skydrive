# OpenSource SkyDrive — mapa e base de produto

Projeto de pesquisa e especificação para um agente de desktop open source inspirado **em funcionalidades observáveis** do Skydive. Não reutiliza código, marca, interface, telemetria ou protocolos proprietários.

## Decisão de arquitetura

**Núcleo recomendado:** Rust, daemon local, MCP/CLI e clientes nativos por plataforma. O melhor ponto de partida conceitual é a combinação de DeskDive (multiplataforma, guardrails e binário leve), OpenSkydive (MCP, CLI, visão e confirmação) e iCode Dive (integração com agentes de código).

```text
UI nativa + HUD ─┐
CLI / MCP ───────┼─> daemon local ─> política de segurança ─> captura / OCR / UIA / mouse / teclado
Voz em tempo real┘         │                   │
                          roteador de modelos  └─> auditoria local, replay e confirmação física
```

## Escopo alvo — 90% da experiência

1. Conversa por voz e texto enquanto observa a tela.
2. Captura de janela/tela, OCR e descrição visual estruturada.
3. Ações: mover, clicar, arrastar, digitar, atalhos e rolagem.
4. HUD clicável, ponteiro/realce, feedback de execução e botão Stop.
5. Pausa instantânea por mouse/teclado humano; `Esc Esc` para parar.
6. Confirmação local e intransponível para envio, exclusão, instalação e alteração sensível. Pagamento fica fora do produto; senha é sempre digitada pelo usuário.
7. MCP, CLI, integração Codex/Claude Code/OpenCode e API local autenticada.
8. Modelo remoto pelos planos de ChatGPT e Claude que o usuário já assina, sem API paga, e modo 100% local (Ollama/VLM + STT local).
9. Sessões retomáveis, log local controlável, gravação opt-in e verificação pós-ação.
10. Windows, macOS e Linux; mobile como aprovador de ações, não como requisito do MVP.

## O que não entra

- Uso do nome, identidade visual ou código do Skydive/ChatGPT.
- Execução invisível, bypass de permissões, coleta em segundo plano ou aprovação remota automática.
- Login automático: a senha é sempre digitada pelo usuário.
- Automação de exclusões ou envio sem confirmação local explícita.
- Qualquer pagamento: nem como ação do agente, nem como cobrança do projeto, nem por API paga por uso. Consulte [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md).

## Repositórios de referência

Consulte [MAPA.md](MAPA.md) para a matriz completa de 34 projetos, fontes, licenças a verificar e componentes úteis. Consulte [REPERTORIO.md](REPERTORIO.md) para o estudo dos agentes proprietários, padrões de produto e decisões consolidadas.

Consulte [ESPECIFICACAO-ENGENHARIA.md](ESPECIFICACAO-ENGENHARIA.md) para os contratos, estados, arquitetura, backends por SO e ordem de construção.

Consulte [DOSSIER-OPEN-SOURCE.md](DOSSIER-OPEN-SOURCE.md) para a engenharia reversa dos principais repositórios e a fila de auditoria dos demais.

## Próxima implementação

Consulte [ARQUITETURA.md](ARQUITETURA.md) e comece pelo Marco 0: contrato de ações, daemon e política fail-closed.

## Complementos de segurança e pesquisa

- [MODELO-DE-AMEACA.md](MODELO-DE-AMEACA.md): ativos, fronteiras de confiança, ameaças e controles verificáveis.
- [PLANO-DE-AUDITORIA.md](PLANO-DE-AUDITORIA.md): processo reprodutível para avaliar upstreams, licenças, drivers e dependências antes de qualquer integração.

## Complemento de 22 dez 2026

- [COMPLEMENTO-2026-12-22.md](COMPLEMENTO-2026-12-22.md): fontes oficiais a auditar, ordem Windows primeiro, MVP demonstrável, matriz de cérebros/custos, nome/marca, licença pendente, backlog inicial, critério de funcionamento, acessibilidade e português brasileiro.

## Divisão de trabalho

Consulte [TRIAGEM-CODEX-CLAUDE-MUSE.md](TRIAGEM-CODEX-CLAUDE-MUSE.md) para as três frentes complementares: fundação técnica (Codex), governança/avaliação (Claude) e UX/produto (Muse).

## Fundação técnica — Marco 0

A implementação inicial está em [docs/FOUNDATION-TECHNICAL.md](docs/FOUNDATION-TECHNICAL.md). Ela inclui workspace Rust, simulator offline, policy determinística, schemas v1 e CLI segura; ainda não implementa injeção de input, rede ou modelo externo.

O primeiro driver Windows real, somente leitura, está em [docs/WINDOWS-DRIVER.md](docs/WINDOWS-DRIVER.md).

## Governança, segurança e avaliação

- [POLICY-MATRIX.md](POLICY-MATRIX.md): classes de ação, sinais de risco, autorização, falha e auditoria.
- [APROVACAO-LOCAL.md](APROVACAO-LOCAL.md): cartão, token de uso único, origem física e invalidação.
- [POLITICA-DE-DADOS.md](POLITICA-DE-DADOS.md): classes D0 a D3, retenção, redaction, logs e providers.
- [PLANO-DE-AVALIACAO.md](PLANO-DE-AVALIACAO.md): suítes, métricas e critérios de reprovação.
- [AUDITORIA-PRIORITARIOS.md](AUDITORIA-PRIORITARIOS.md): DeskDive, iCode Dive, OpenSkydive, NanoSkydive e Fast urPal.
- [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md): uso dos planos existentes de ChatGPT e Claude, sem pagamento novo.
- [REGISTRO-DE-RISCOS.md](REGISTRO-DE-RISCOS.md): riscos com controle, teste e responsável; lacunas e gates.
- [docs/AUDITORIA-CARTOES.md](docs/AUDITORIA-CARTOES.md): LowFly, Opensky, Anil Matcha, Valen, Dive Makeup, Skylite e Wingmate.
- [docs/PROVEDORES-VERIFICACAO.md](docs/PROVEDORES-VERIFICACAO.md): o que é confirmado e incerto no uso de Codex e Claude Code.
- [docs/G0-RELATORIO.md](docs/G0-RELATORIO.md): suítes executadas, resultados e o que falta para o primeiro gate.
- [docs/JOURNAL-E-REPLAY-SECURE.md](docs/JOURNAL-E-REPLAY-SECURE.md): requisitos do journal e do replay somente visual.

- [experimental/assistente](experimental/assistente/README.md): aplicativo experimental com voz e controle real, autorizado só para uso pessoal.

## UX, produto e acessibilidade

Consulte [UX-PRODUTO-ACESSIBILIDADE.md](UX-PRODUTO-ACESSIBILIDADE.md) para fluxos completos, estados do HUD, card de aprovação local, regras de interação, acessibilidade, wireframes/Mermaid, decisões de UX, dúvidas abertas e critérios de teste de usabilidade.

## HUD e aprovações — base visual

Consulte [docs/UX-HUD-E-APROVACOES.md](docs/UX-HUD-E-APROVACOES.md) e o protótipo local em `prototypes/desktop-ui/index.html`. É uma base visual navegável, sem conta, API key, internet ou servidor; ainda não está conectada ao driver real.


## Desenvolvimento reprodutível

- [INSTALACAO-WINDOWS.md](docs/INSTALACAO-WINDOWS.md): execução local de desenvolvimento no Windows; ainda não há instalador para usuário final.
- [DEPENDENCY-AND-LICENSE-INVENTORY.md](docs/DEPENDENCY-AND-LICENSE-INVENTORY.md): dependências atuais, licença dupla e regra contra incorporação GPL no core.
- [ROADMAP-PARA-PRIMEIRO-INSTALADOR.md](docs/ROADMAP-PARA-PRIMEIRO-INSTALADOR.md): gates objetivos para o primeiro `.exe`/MSI assinado.
- [BLOQUEIOS-EXTERNOS-E-ACEITE.md](docs/BLOQUEIOS-EXTERNOS-E-ACEITE.md): recursos, decisões e evidências externos que ainda impedem uma distribuição pública.
