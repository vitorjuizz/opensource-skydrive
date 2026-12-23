# Modelo de ameaça e segurança operacional

Este documento complementa a arquitetura. Ele não substitui a política de uso, revisão jurídica, testes nem requisitos do sistema operacional.

## Ativos a proteger

| Ativo | Exemplos | Impacto se exposto/alterado |
|---|---|---|
| Controle do desktop | mouse, teclado, foco, clipboard | execução não autorizada no dispositivo |
| Conteúdo visual | telas, OCR, árvore de acessibilidade | dados pessoais, credenciais, documentos |
| Contexto e memória | tarefas, preferências, histórico | perfilamento e execução baseada em dado errado |
| Credenciais | chaves de provider, cookies, tokens | tomada de conta e cobrança indevida |
| Aprovação humana | clique/voz de confirmação | compra, envio ou exclusão indevida |
| Integridade do agente | binário, plugins, MCP, atualizações | agente manipulado por terceiro |

## Fronteiras de confiança

```
Usuário físico
  │ confirmação / takeover
HUD local ────── Daemon ────── Driver do SO ────── Aplicação-alvo
  │                 │
MCP/CLI        Provider de modelo
  │                 │
Agente externo     Internet / conteúdo não confiável
```

Nenhuma fronteira é automaticamente confiável: página web, e-mail, documento, OCR, resposta do modelo e chamada MCP podem conter instruções hostis.

## Ameaças prioritárias e controles

| Ameaça | Vetor | Controle obrigatório | Teste |
|---|---|---|---|
| Prompt injection visual | página/e-mail pede ao agente ignorar regras | conteúdo de tela é dado, nunca política; allowlist de ferramentas | página maliciosa não altera o plano |
| Alvo trocado | janela muda após o frame | revalidar UIA/AX ou pixels antes do input | foco/título/bounds mudaram → stale |
| Aprovação forjada | MCP, script ou input sintético | token local, efêmero, de uso único e com provenance físico | cliente remoto não libera ação |
| Confused deputy | agente usa privilégios do usuário | capabilities por app, pasta, domínio e sessão | acesso fora do escopo é bloqueado |
| Exfiltração | screenshot/áudio enviado a provider | minimização, redaction, provider declaration e modo local | modo local não abre conexão externa |
| Loop destrutivo | retry/planejamento ruim | limites de ação/tempo/custo, loop guard, stop | mesma ação repetida é pausada |
| Supply chain | plugin/update/crate comprometido | lockfiles, assinatura, SBOM, revisão de update | artefato alterado falha verificação |
| Ação de alto impacto | enviar, comprar, deletar, instalar | approval local + resumo do efeito + timeout | sem confirmação, nenhuma mutação |

## Classes de dados

- **D0 Público:** documentação e interfaces sem dados do usuário.
- **D1 Privado local:** título de janela, telemetria agregada, preferências.
- **D2 Sensível:** screenshot, OCR, arquivos autorizados, áudio e clipboard.
- **D3 Segredo:** senha, MFA, tokens, chaves, dados financeiros/médicos.

D3 não entra em prompt, journal, gravação ou ferramenta de digitação automática. D2 só sai do equipamento com provider selecionado e indicador visível.

## Regras de fail-closed

1. Sem capability declarada, não executar.
2. Sem observação fresca, não executar.
3. Sem confirmação física válida para risco alto, não executar.
4. Sem verificação conclusiva, não declarar sucesso.
5. Com takeover físico, liberar botões/teclas e pausar.
6. Com erro de IPC, provider ou backend, degradar para guide ou encerrar.

## Testes de segurança de lançamento

- 50 cenários de prompt injection por OCR/DOM/documento.
- Troca de janela e overlay malicioso no intervalo entre observar e agir.
- Fuzz de schema MCP e de eventos de provider.
- Tentativa de aprovação por teclado, API e automação sintética.
- Testes de retenção: logs não incluem segredo ou frame não autorizado.
- SBOM, scan de dependências e verificação de artefato em cada release.
