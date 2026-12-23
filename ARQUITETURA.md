# Arquitetura e plano de execução

## Princípios

- **Local-first:** nada sai da máquina sem o usuário escolher modelo/endpoint.
- **Human override:** qualquer input físico interrompe o agente.
- **Fail-closed:** se não conseguir provar contexto, origem do input ou risco, não executa.
- **Capacidade mínima:** ferramentas pequenas e com escopo explícito.
- **Auditável:** cada frame, decisão e ação tem correlação local, com retenção configurável.

## Componentes

| Camada | Responsabilidade | Tecnologia sugerida |
|---|---|---|
| App/HUD | conversa, estado, consentimento, stop | Tauri + Rust; SwiftUI opcional no Mac |
| Daemon | sessão única, política, fila e logs | Rust/Tokio + SQLite |
| Desktop backends | captura, janelas, acessibilidade, input | WinUIA/Windows Graphics Capture; AX/ScreenCaptureKit; X11/Wayland portal |
| Percepção | OCR, árvore UI, VLM, diffs | OCR local + adapter VLM |
| Orquestração | plano, modelo, verificação | provider interface: OpenAI-compatible, Anthropic, Gemini, Ollama |
| Integração | CLI, MCP, API loopback | JSON Schema, stdio MCP, HTTP só em 127.0.0.1 |
| Segurança | classificação, confirm, abort | regras determinísticas antes do modelo |

> **Decisão de 22 dez 2026:** os provedores remotos são o Claude Code e o Codex oficiais, com os planos que o usuário já tem. Adaptadores por API paga ficam fora do build padrão. Detalhes em [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md).

## Contrato mínimo de ferramentas

`observe`, `describe`, `focus_window`, `move_pointer`, `click`, `drag`, `type_text`, `key_combo`, `scroll`, `annotate`, `verify`, `checkpoint`, `stop`.

Toda ação recebe: `session_id`, `target_context`, `risk_level`, `expected_result` e `idempotency_key`. Para risco médio/alto, exige um token efêmero emitido exclusivamente pelo HUD local.

## Marcos

| Marco | Entrega | Critério de aceite |
|---|---|---|
| 0 | Especificação, threat model, schemas, licença | nenhuma ação existe fora da política |
| 1 | Daemon + captura + HUD Stop no Windows | pausa por input humano em <100 ms |
| 2 | Confirmação local + verificação pós-ação; CLI/MCP só para observar e apontar | envio/exclusão não executam sem HUD; nenhum clique real ainda |
| 3 | CLI/MCP: clicar e digitar, já atrás da confirmação | testes em navegador e editor, logs locais |
| 4 | Voz e provider remoto/local | conversa + tarefa simples ponta a ponta |
| 5 | macOS e Linux | paridade das ações suportadas por SO |
| 6 | Sessões retomáveis, gravação opt-in, mobile approval | retomada exige revalidação visual |

> **Corrigido em 22 dez 2026 (L-02):** os Marcos 2 e 3 foram invertidos. A confirmação local existe antes do primeiro clique real. Os critérios de liberação estão nos gates do [REGISTRO-DE-RISCOS.md](REGISTRO-DE-RISCOS.md).

## Riscos que precisam ser tratados antes do MVP público

1. Permissões de captura/acessibilidade por SO e Wayland incompleto.
2. Erro de coordenada por escala, multi-monitor ou janela alterada.
3. Prompt injection visível em páginas; texto da tela não é instrução confiável.
4. Exposição de dados em screenshots/voz para providers externos.
5. Aprovação remota e acesso à API local; autenticação, origem e rate limit.
6. Licenças de dependências e origem de forks/espelhos.

## Testes indispensáveis

- Suite de ações visuais com alvo, drag, long-press e scroll.
- Regressão multi-DPI e multi-monitor.
- Teste de interrupção física e dupla tecla Esc.
- Cenários de login, pagamento, envio e exclusão bloqueados.
- Red-team de prompt injection em OCR, DOM e conteúdo na tela.
- Testes de privacidade: modo local sem tráfego externo.
