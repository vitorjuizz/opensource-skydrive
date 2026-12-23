# Verificação dos provedores: Codex e Claude Code

**Dono:** Claude. **Consulta:** 22 dez 2026. Complementa [PROVEDORES-E-PLANOS.md](../PROVEDORES-E-PLANOS.md), que continua valendo. Não é parecer jurídico.

**Nada aqui foi testado com conta real.** As páginas mudam sem aviso; parte das consultas à OpenAI veio de cópia guardada em 21 dez 2026.

| Marca | Significado |
|---|---|
| **Confirmado** | Escrito em página oficial lida nesta data |
| **Parcial** | Visto só em trecho de página oficial, sem leitura completa |
| **Incerto** | Sem fonte oficial clara; tratar como risco |

## 1. Resumo

- A **rota A**, em que o Claude Code ou o Codex chama o SkyDrive por MCP, continua a de menor risco.
- A **rota B com Claude** continua só para uso pessoal. A leitura de hoje trouxe um conflito novo, na seção 3.
- O bloqueio de cobrança precisa cobrir **mais variáveis** do que as listadas antes, na seção 6.
- Usar o plano grava conteúdo no computador e no provedor, mesmo sem API.

## 2. Login e credenciais

| Ponto | Claude Code | Codex |
|---|---|---|
| Login do plano | **Confirmado:** [conta Claude pelo navegador](https://code.claude.com/docs/en/authentication) | **Confirmado:** [Sign in with ChatGPT](https://learn.chatgpt.com/docs/auth) |
| Onde fica no Windows | **Confirmado:** `%USERPROFILE%\.claude\.credentials.json`, protegido pelas permissões do perfil | **Confirmado:** cofre do sistema ou `auth.json` em texto, conforme `cli_auth_credentials_store` |
| Como exigir o plano | **Confirmado:** `forceLoginMethod` com `claudeai` | **Confirmado:** `forced_login_method = "chatgpt"`; credencial diferente encerra a sessão |
| Como conferir | **Confirmado:** `/status` e `claude auth status --text` | **Confirmado:** `account/read` no app-server |
| Login vencido | **Confirmado:** pode passar para **outra credencial salva**, com cobrança em outra organização | **Incerto** |

Regra para nós: PLN-02 vale para os dois arquivos. O SkyDrive não os abre nem para conferir se existem.

## 3. Uso do plano por outro programa

| Pergunta | Claude | ChatGPT, via Codex |
|---|---|---|
| Programa de terceiro pode oferecer o login? | **Confirmado: não.** Também não pode [encaminhar pedidos pelo plano do usuário nem guardar a credencial](https://code.claude.com/docs/en/legal-and-compliance) | **Confirmado:** app local ou aberto [pode continuar](https://learn.chatgpt.com/docs/app-server) com o app-server; Sign in with ChatGPT é o recomendado |
| Usuário pode entrar na CLI oficial sem modificação? | **Confirmado: sim** | **Confirmado: sim** |
| Produto comercial ou hospedado? | **Confirmado:** executar o Claude Code dentro de um produto exige aceitar os termos comerciais e outras condições | **Confirmado:** o login do app-server nunca foi permitido nesse caso |
| Servidor MCP local do usuário, rota A | **Incerto:** a página legal não trata do caso | **Incerto:** não encontramos regra específica |

### Conflito novo na rota B com Claude

A página legal diz que quem executa o Claude Code no próprio produto **não pode retirar nem restringir** os métodos de login. Nossa PLN-05 exige aceitar só o login do plano. Não sabemos se conferir o método e recusar iniciar conta como restrição, nem se um projeto aberto e gratuito entra nessa regra.

Até haver resposta, não distribuir a rota B com Claude. Isso entra na pergunta da L-15:

1. Um aplicativo local, aberto e gratuito pode iniciar o `claude -p` já instalado e logado pelo usuário?
2. Ele pode recusar iniciar quando a credencial ativa não for a do plano?
3. A regra muda se o usuário apenas registrar o SkyDrive como servidor MCP?

## 4. Limites e uso do plano

| Ponto | Situação |
|---|---|
| `claude -p` com login do plano | **Confirmado:** consome os limites da assinatura. A mudança anunciada para 15 jun 2026 [foi suspensa](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) |
| Créditos mensais de API nos planos Max, Ultra e Team | **Confirmado:** só valem com **chave de API**. Não usar: contraria a PLN-03 |
| Uso esperado | **Confirmado:** limites do Claude supõem uso comum e individual |
| Limites do ChatGPT | **Parcial:** ChatGPT e Codex passam a [dividir a cota](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-usage-li) nos planos Plus, Pro e Business. O SkyDrive pode gastar a cota do chat do usuário |
| Cota restante | **Confirmado:** `account/rateLimits/read` no Codex. No Claude, forma estável para programa: **incerta** |
| Números exatos | Não registrados de propósito: variam por plano e data |

## 5. Dados enviados e retenção

| Ponto | Claude Code, plano pessoal | Codex, plano pessoal |
|---|---|---|
| O que sai | **Confirmado:** [pedidos e respostas](https://code.claude.com/docs/en/data-usage). Resultado de ferramenta MCP entra na conversa | Conversa e resultado de ferramentas. Lista oficial completa: **incerta** |
| Treino | **Confirmado:** depende da opção de privacidade da conta | **Parcial:** a opção "Improve the model for everyone" [vale também para o Codex](https://help.openai.com/en/articles/7730893-data-controls-in-chatgpt) |
| Retenção no provedor | **Confirmado:** 30 dias com a opção desligada; **5 anos** com ela ligada | **Incerto** para uso local em conta pessoal |
| Cópia no computador | **Confirmado:** conversas em **texto simples** em `~/.claude/projects/`, por 30 dias, ajustável em `cleanupPeriodDays`. Sessões do aplicativo desktop podem ficar mais | **Parcial:** [`history.jsonl`](https://learn.chatgpt.com/docs/config-file/config-advanced) e registros em `~/.codex`, conforme a configuração. Prazo: **incerto** |
| Telemetria | **Confirmado:** métricas e, em contas pessoais, relatório de erro. Desligar com `DISABLE_TELEMETRY` e `DISABLE_ERROR_REPORTING` | **Incerto:** opções não conferidas na fonte oficial |
| Envio de comentário | **Confirmado:** `/feedback`, `/bug` e `/share` enviam a conversa, guardada por 5 anos | **Incerto** |

**Consequência:** texto de tela devolvido pelo SkyDrive pode ficar no histórico do agente, fora da nossa expiração e do nosso "apagar tudo". Por isso o MCP devolve o mínimo, e o HUD precisa avisar antes do primeiro uso.

## 6. Bloqueios de cobrança

### Claude Code

[A ordem oficial](https://code.claude.com/docs/en/authentication) põe estas credenciais acima do login do plano:

| Item | Já estava na nossa lista? |
|---|---|
| `CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY` | Sim |
| `ANTHROPIC_AUTH_TOKEN` e `ANTHROPIC_API_KEY`; com `-p` a chave é usada sem perguntar | Sim |
| `apiKeyHelper` | Sim |
| `CLAUDE_CODE_OAUTH_TOKEN` | **Não.** É do plano, mas pode ser de outra conta |
| `ANTHROPIC_PROFILE` | Em parte, como "perfil da Anthropic" |
| `ANTHROPIC_FEDERATION_RULE_ID` com `ANTHROPIC_ORGANIZATION_ID` | **Não** |
| Perfil ativo de federação em `%APPDATA%\Anthropic` | **Não** |
| `CLAUDE_CODE_USE_ANTHROPIC_AWS` | **Não** |
| Login do Claude Console, com ou sem chave salva | **Não** |
| `ANTHROPIC_BASE_URL`, que troca o destino | **Não.** É desvio de dados, além de cobrança |

A lista vai envelhecer. Por isso a PLN-04 deve usar **lista permitida**: o processo filho recebe só as variáveis conhecidas, e o resto é descartado.

### Codex

| Item | Situação |
|---|---|
| Login por chave de API | **Confirmado:** cobrado à parte. Barrar com `forced_login_method` |
| Endereço trocado: `openai_base_url`, `chatgpt_base_url`, `model_provider` | **Parcial:** o Codex ignora esses campos na configuração do projeto. Configuração do usuário e perfis precisam ser conferidos |

### Conta do usuário

| Provedor | Fato | O que orientar |
|---|---|---|
| Claude | **Parcial:** créditos de uso continuam a sessão depois do limite, a preço de API, e podem ter [recarga automática](https://support.claude.com/en/articles/12429409-manage-usage-credits-for-paid-claude-plans). O usuário precisa ativar | Conferir em Settings > Usage e deixar desligado |
| ChatGPT | **Parcial:** créditos e [recarga automática](https://help.openai.com/en/articles/12642688) existem para Plus e Pro | Conferir na página de uso e deixar desligado |

**O SkyDrive não consegue garantir que essas opções estejam desligadas.** Isso é risco residual e deve aparecer ao usuário.

## 7. Checklist antes de cada release

Resposta "não" ou "não sei" bloqueia a rota afetada. Registrar data, versão das CLIs, link e quem conferiu.

### Termos

- [ ] Reler a página legal do Claude Code e as páginas de autenticação e app-server do Codex.
- [ ] A rota B com Claude tem resposta escrita da Anthropic, ou continua fora da distribuição.
- [ ] O projeto continua local, aberto e sem cobrança. Se mudou, reavaliar a rota do Codex.
- [ ] Nome e textos não sugerem parceria com OpenAI ou Anthropic.

### Cobrança

- [ ] Comparar a ordem de credenciais publicada com a lista da seção 6.
- [ ] AV-PLN-01 cobre cada item da seção 6, inclusive os marcados "Não".
- [ ] Teste com login vencido **e** segunda credencial salva: a sessão pausa.
- [ ] Teste com cota esgotada: a sessão pausa, sem trocar rota ou conta (AV-PLN-02).
- [ ] O primeiro uso mostra como conferir créditos e recarga automática.

### Dados

- [ ] Reler retenção e treino dos dois provedores. Campo sem fonte aparece como "desconhecido".
- [ ] O HUD avisa que o agente externo pode guardar a conversa em texto simples.
- [ ] Resposta MCP conferida com segredos-isca (AV-PRI-03).
- [ ] Nenhum acesso aos arquivos de credencial (AV-PLN-03).

### Técnica

- [ ] Versões mínima e máxima testadas de cada CLI registradas.
- [ ] Rota B: nenhuma ferramenta além das do SkyDrive (AV-PLN-04).
- [ ] Transporte do Codex por stdio. WebSocket é experimental e sem suporte.
- [ ] Nenhum método experimental do app-server em uso, ou exceção justificada.
- [ ] Nenhuma CLI baixada, atualizada ou modificada pelo SkyDrive.

**Validade:** 30 dias, ou até mudar a versão de uma das CLIs, o que vier primeiro.

## 8. O que continua incerto

1. Resposta da Anthropic às três perguntas da seção 3.
2. Retenção do Codex local em conta pessoal e prazo do histórico em disco.
3. Telemetria do Codex e como desligá-la, em fonte oficial.
4. Como ler a cota do Claude por programa, de forma estável.
5. Comportamento do Codex com login vencido e chave de API salva.
6. Combinação exata de opções que deixa só as ferramentas do SkyDrive em cada CLI.
7. Relatos de usuários sobre [créditos usados antes do fim da cota](https://github.com/anthropics/claude-code/issues/32544) no Claude Code. São relatos, não fato confirmado; reforçam manter créditos desligados.

## 9. Mensagem pronta para a Anthropic (L-15 e L-25)

Enviar pelo [formulário indicado na página legal](https://www.anthropic.com/contact-sales?utm_source=claude_code&utm_medium=docs&utm_content=legal_compliance_contact_sales). **Ainda não foi enviada.** Guardar a resposta com a data.

> Hello,
>
> I maintain a free, open-source Windows app that helps people find controls on their own screen. It runs locally and has no paid tier. Before I release it, I want to be sure it follows your terms for Claude Code, so I would be grateful for a written answer to three questions:
>
> 1. May the app start the unmodified Claude Code that the user has already installed, using `claude -p` and the user's own Claude subscription login? The app would never see, store or transmit the credentials.
> 2. May the app refuse to start when the active credential is an API key or a cloud provider instead of the subscription? The aim is to spare users unexpected charges, but your terms say that products may not restrict authentication methods.
> 3. Does the answer change if the app never starts Claude Code, and the user only registers it as a local MCP server?
>
> Until I hear from you, the first option stays out of the release. Thank you for your help.
