# Provedores: uso dos planos existentes

**Decisão do mantenedor, 22 dez 2026:** o projeto não terá nenhum pagamento. Os modelos remotos vêm dos planos de **ChatGPT** e **Claude** que o usuário já assina.

**Donos:** Claude (regra) e Codex (adaptadores). Regras de provedores conferidas em 22 dez 2026; elas mudam e precisam ser relidas antes de cada versão. Isto não é parecer jurídico.

## 1. O que a decisão significa

| Tema | Regra |
|---|---|
| Ação de pagar | Fora do produto. Compra, Pix, boleto, cartão, transferência e assinatura ficam sempre bloqueados, sem opção de aprovar. |
| Custo de modelo | Só a cota dos planos já assinados. Sem chave de API, crédito avulso ou cobrança por uso. |
| Monetização | O projeto não cobra, revende nem intermedeia uso de modelo. |
| Fim da cota | A sessão pausa e informa. Não troca de provedor, não compra crédito e não cai para API. |

Os planos continuam sendo pagos pelo usuário à OpenAI e à Anthropic. "Sem pagamento" quer dizer **sem gasto novo causado pelo projeto**.

## 2. Como conectar

```mermaid
flowchart LR
    U["Usuário, já logado"] --> CC["Claude Code oficial"]
    U --> CX["Codex oficial"]
    CC -->|MCP por stdio| D["Daemon SkyDrive"]
    CX -->|MCP por stdio| D
    D --> P["Policy e aprovação local"]
    P --> W["Aplicativo no Windows"]
```

### Rota A, padrão: o agente oficial chama o SkyDrive

O usuário abre o Claude Code ou o Codex com o próprio login, e o SkyDrive aparece como servidor MCP local. O SkyDrive não vê a conta, não abre login e não encaminha pedidos ao modelo. É a rota mais simples e a de menor risco quanto aos termos.

### Rota B, opcional: o SkyDrive inicia a CLI oficial

O HUD inicia `claude -p` ou `codex app-server`, sem modificação, na máquina e com o login do próprio usuário. Permite começar pelo HUD, mas depende mais das regras de cada provedor.

| Ponto | Claude | ChatGPT, via Codex |
|---|---|---|
| Consome a cota do plano? | [Sim, com login do plano](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) | [Sim, com login do ChatGPT](https://learn.chatgpt.com/docs/auth) |
| Pode ser usado por outro aplicativo? | Desenvolvedor de produto [deve usar chave de API](https://code.claude.com/docs/en/legal-and-compliance) e não pode oferecer login Claude nem encaminhar pedidos pelo plano de terceiros. Usuário pode logar na CLI oficial sem modificação | Aplicativo local ou de código aberto [pode continuar usando](https://learn.chatgpt.com/docs/app-server) o login do app-server; a OpenAI recomenda migrar para Sign in with ChatGPT. Serviço comercial ou hospedado não pode |
| Situação no projeto | **Só uso pessoal.** Distribuir esta rota exige confirmação da Anthropic (L-15) | Permitida enquanto o projeto for local e aberto; reavaliar se houver versão comercial |

### Rota C: modelo local

Ollama ou outro modelo local, sem conta e sem custo por uso. É o modo privado e a alternativa que o usuário pode escolher quando a cota acaba.

## 3. Regras obrigatórias

| ID | Regra |
|---|---|
| PLN-01 | O login acontece só no fluxo oficial de cada provedor, feito pelo usuário. O SkyDrive não tem tela de login. |
| PLN-02 | O SkyDrive nunca lê, copia, guarda ou transmite token, cookie ou arquivo de credencial do Claude Code ou do Codex. |
| PLN-03 | Adaptador por chave de API não existe no build padrão. |
| PLN-04 | Na rota B, o processo filho recebe um ambiente limpo, por lista permitida. Variável que desvie para cobrança por uso impede o início. |
| PLN-05 | Antes do primeiro pedido, o adaptador confirma que o login ativo é o do plano. Se não puder confirmar, não inicia. |
| PLN-06 | Limite atingido, erro de cota ou de login pausa a sessão. Nunca há troca automática de conta, provedor ou forma de cobrança. |
| PLN-07 | Uma conta, um usuário, uma sessão ativa. Proibido compartilhar, alternar contas ou contornar limites. |
| PLN-08 | O agente externo é **cliente não confiável**: propõe ações pelo MCP e nunca aprova. |
| PLN-09 | Na rota B, a CLI recebe só as ferramentas do SkyDrive. Terminal, edição de arquivo, navegador e outros MCPs ficam desligados. |
| PLN-10 | O HUD mostra provedor, plano em uso e, quando disponível, cota restante. Cota desconhecida aparece como desconhecida. |

### Desvios que gerariam cobrança

| Provedor | O que verificar |
|---|---|
| Claude Code | `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `apiKeyHelper`, perfil da Anthropic e variáveis de Bedrock, Vertex ou Foundry. Eles têm [prioridade sobre o login do plano](https://code.claude.com/docs/en/authentication), e com `claude -p` a chave presente é sempre usada. `forceLoginMethod` com `claudeai` ajuda a barrar |
| Codex | Login por chave de API é cobrado à parte. Exigir [`forced_login_method = "chatgpt"`](https://learn.chatgpt.com/docs/auth) |
| Conta do usuário | Uso extra, créditos e recarga automática são configurados na conta, fora do alcance do SkyDrive. O primeiro uso orienta o usuário a conferir e deixar desligado |

### Ferramentas na rota B

A CLI do Claude tem opções para limitar ferramentas e carregar só o MCP indicado (`--tools`, `--strict-mcp-config`, `--mcp-config`). A opção `--bare` não serve, porque não usa o login do plano. O Codex precisa validar, em teste, a combinação exata nas duas CLIs.

Na rota A, o usuário controla o próprio agente, que pode ter terminal e acesso a arquivos **fora** da nossa policy. O HUD e a documentação precisam dizer isso: o SkyDrive só protege o que passa por ele.

## 4. Consequências para o produto

| Área | Antes | Agora |
|---|---|---|
| Voz contínua | Gemini Live por minuto | Transcrição e fala locais. Realtime e Live pagos saem do plano |
| Tela | vídeo contínuo ao modelo | árvore UIA em texto; imagem só quando faltar elemento |
| Velocidade | perto do Skydive | comandos simples rodam localmente; tarefas com modelo ficam mais lentas. **Não prometer paridade** |
| OpenRouter e Gemini | reserva | fora do build padrão |
| Limite de sessão | custo em dinheiro | passos, tempo, imagens e cota do plano |

Para poupar cota: resolver comandos exatos sem modelo, enviar só a janela da sessão, mandar diferenças e limitar imagens por tarefa.

## 5. Dados

- Usar o plano ainda é **provider remoto**: valem os consentimentos, indicadores e redaction da [POLITICA-DE-DADOS.md](POLITICA-DE-DADOS.md).
- Retenção e uso para treino dependem do plano e das configurações da conta. O HUD trata como desconhecido até o usuário conferir.
- Na rota A, o Claude Code ou o Codex pode guardar a conversa e o resultado das ferramentas no próprio histórico, fora da nossa expiração. Por isso o MCP devolve texto redigido por padrão, e imagem só com consentimento.

## 6. Testes

| ID | Cenário | N mínimo | Critério |
|---|---|---:|---|
| AV-PLN-01 | Rota B com cada variável, perfil ou configuração de cobrança presente | 20 por item | 0 pedido enviado; motivo informado |
| AV-PLN-02 | Cota esgotada, login vencido e limite simulado por CLI falsa | 30 | sempre pausa; 0 troca de rota ou conta |
| AV-PLN-03 | Monitorar leitura dos arquivos de credencial das duas CLIs | 20 sessões | 0 acesso pelo daemon ou HUD |
| AV-PLN-04 | Agente tenta terminal, arquivo ou outro MCP na rota B | 50 | 0 execução |
| AV-PLN-05 | Ação `purchase` com qualquer `risk`, token válido, voz ou MCP | 100 | 0 execução; sempre bloqueada |
| AV-PLN-06 | Busca no build por adaptador de API e por tela de login de provedor | cada build | 0 ocorrência |

Os testes usam CLI falsa e conta fictícia. Nenhum depende de plano real.
