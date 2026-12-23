# Política de dados e privacidade operacional

**Dono:** Claude (regra). **Implementação:** Codex. **Comunicação ao usuário:** Muse. **Versão:** 0.1, 22 dez 2026.

Descreve comportamento técnico desejado. **Não é declaração de conformidade com a LGPD nem com outra norma**; isso depende de revisão jurídica do produto real.

## 1. Classificação

As definições de D0 a D3 são as do [MODELO-DE-AMEACA.md](MODELO-DE-AMEACA.md). Regras de uso:

| Classe | Conteúdo | Pode ir ao modelo local | Pode ir a provider remoto | Pode ser gravado |
|---|---|---|---|---|
| **D0** Público | documentação, telas de teste | Sim | Sim | Sim |
| **D1** Privado local | preferências, métricas locais, nome do aplicativo | Sim | Só o necessário para a tarefa | Sim, com prazo |
| **D2** Sensível | frame, OCR, árvore UIA, áudio, transcrição, clipboard, arquivo | Sim | Só com provider escolhido e indicador visível | **Não por padrão** |
| **D3** Segredo | senha, MFA, token, chave, dado financeiro ou médico | **Não** | **Não** | **Nunca** |

| ID | Regra |
|---|---|
| DAD-01 | Na dúvida, o dado é D2. Mistura de classes assume a maior. |
| DAD-02 | Título de janela é D1 só para uso interno. Para gravar ou enviar, é tratado como D2, pois pode conter nome, assunto ou documento. |
| DAD-03 | Resumo, embedding ou descrição feita por modelo herda a classe do original. |
| DAD-04 | Dado financeiro ou médico visível numa janela suspende a captura quando for detectado. A detecção é falha; a exclusão por aplicativo é o controle principal. |

## 2. Retenção padrão

| Dado | Onde fica | Prazo padrão | Opção do usuário |
|---|---|---|---|
| Frame, OCR, árvore UIA | memória | até a ação ser verificada, no máximo 60 s | gravação opt-in por sessão, prazo de 7 dias |
| Áudio bruto | memória | até transcrever, no máximo 60 s | nenhuma no MVP |
| Transcrição e pedido | memória | até o fim da sessão | salvar histórico, opt-in |
| Clipboard | memória | até restaurar o conteúdo anterior | nenhuma |
| Journal de metadados | disco, pasta do usuário | 30 dias | 0 a 90 dias |
| Preferências | disco | até o usuário apagar | apagar a qualquer momento |
| Credencial de provider | só no aplicativo oficial do provider; o SkyDrive não guarda | não se aplica | sair da conta no aplicativo oficial |
| Chave e token de aprovação | memória do daemon | processo e 5 s | nenhuma |

- Gravação opt-in mostra indicador permanente e nunca é ligada por MCP, CLI, modelo ou arquivo de projeto.
- Expiração roda no início do daemon e a cada 24 h. Se falhar, novas gravações param.
- Arquivo de troca, hibernação e relatório de falha do sistema podem conter memória do processo. O MVP desativa o próprio relatório de falha com conteúdo e documenta o restante como risco residual.

## 3. Redaction

Ordem obrigatória: capturar, **redigir em memória**, só então enviar ou gravar.

1. Excluir janelas da lista de bloqueio: gerenciador de senhas, banco, autenticador e o próprio HUD.
2. Cobrir com preto opaco todo campo `IsPassword`, com margem, antes e depois de redimensionar.
3. Remover da árvore UIA o valor e os filhos desses campos.
4. Aplicar detectores de formato a OCR e texto: chave de API, token, cartão com dígito verificador, CPF, código de uso único.
5. Conferir o resultado. Se a árvore falhar, se o limite do campo for desconhecido ou se a máscara não puder ser confirmada, **descartar o frame**.

| ID | Regra |
|---|---|
| DAD-05 | Desfoque e pixelização não são aceitos como redaction. |
| DAD-06 | Detector por formato é camada extra. Não encontrar nada não prova ausência de segredo. |
| DAD-07 | Falha de redaction descarta o frame e pausa. Não existe "enviar mesmo assim". |

## 4. Segredos

| ID | Regra |
|---|---|
| DAD-08 | Segredo é proibido em prompt, contexto, ferramenta, screenshot persistido, journal, log, exportação, argumento de processo, issue e repositório. |
| DAD-09 | Credencial de provider pertence ao Claude Code ou ao Codex oficial. Daemon, HUD, MCP e modelo não a leem nem copiam. |
| DAD-10 | Se o usuário colar um segredo no pedido, o envio é interrompido, o texto sai da memória e o HUD explica o motivo sem repetir o valor. |
| DAD-11 | O agente não digita segredo, mesmo que o usuário peça. O caminho é o handoff. |
| DAD-12 | Durante o handoff, a captura e o microfone ficam suspensos. |

## 5. Journal, logs e exportação

O journal aceita apenas campos de uma **lista permitida**; campo desconhecido é descartado.

```text
ts, session_id, action_id, correlation_id, policy_version, dictionary_version,
app_id, window_ref, kind, class, signals[], origin, decision, reason_code,
approval_ref, result, verification, latency_ms, provider_id, bytes_out, plan_usage
```

| ID | Regra |
|---|---|
| DAD-13 | `window_ref`, `approval_ref` e impressões de conteúdo usam HMAC com chave da instalação. Hash simples não serve: texto curto pode ser descoberto por tentativa. D3 não recebe nem HMAC. |
| DAD-14 | As entradas são encadeadas para revelar alteração acidental ou edição simples. Isso não protege contra quem controla a conta do usuário. |
| DAD-15 | Mensagem de erro do provider passa por redaction antes do log. |
| DAD-16 | Exportar é gesto físico no HUD, mostra prévia, gera arquivo local e nunca envia. |
| DAD-17 | Exportação sai sem D2 por padrão. Incluir frame opt-in exige marcar item por item. |
| DAD-18 | "Apagar tudo" remove journal, gravações, histórico e chave da instalação, e informa o que falhou. Não promete apagamento físico em SSD nem exclusão no provider. |
| DAD-19 | Replay só desenha. Não chama driver, modelo nem rede. |

## 6. Provider local e remoto

Todo adaptador declara: destino, modalidades, classes de dados aceitas, retenção, uso em treino, região, fonte e data dessas informações. Campo desconhecido aparece como **desconhecido**, nunca como "não".

| Regra | Local | Remoto |
|---|---|---|
| Destino | endereço literal de loopback | HTTPS, sem redirecionamento a outro host |
| Consentimento | na sessão | por provider, antes do primeiro byte |
| Indicador | "Local" | nome do provider, sempre visível enquanto envia |
| Dados | D0 a D2 | D0, D1 necessário e D2 redigido |
| Falha | parar ou cair para guide | parar; **nunca** trocar de provider sozinho |

| ID | Regra |
|---|---|
| DAD-20 | No modo local, o processo não abre conexão externa: sem atualização, telemetria, clima, fonte, DNS ou download de modelo. |
| DAD-21 | "Local" exige prova. Um servidor em loopback pode repassar pedidos à nuvem, então modelo marcado como remoto é recusado e o teste AV-PRI-02 observa também o processo do servidor. |
| DAD-22 | Trocar de local para remoto encerra a sessão e abre outra, com novo consentimento. |
| DAD-23 | Telemetria começa desligada e nunca inclui D2 ou D3. |

No uso dos planos de ChatGPT e Claude, o envio parte do aplicativo oficial. Valem também as regras PLN-01 a PLN-10 de [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md).

## 7. Dados de outras pessoas

A tela mostra mensagens, nomes e documentos de quem não consentiu. Controles do MVP: captura só da janela escolhida, exclusão por aplicativo, sem gravação padrão e sem uso para treinar modelos do projeto. Antes de oferta comercial, uma revisão jurídica precisa avaliar base legal, papéis, contratos com providers, transferência internacional e direitos do titular.
