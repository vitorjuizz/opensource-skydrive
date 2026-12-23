# Complemento de 22 dez 2026 — correções de fonte, Windows primeiro e próximos passos

Este documento **complementa** os arquivos existentes. Nada foi apagado ou
substituído. Quando uma fonte abaixo divergir de uma anotação anterior, vale
esta para fins de auditoria, mantendo o histórico do raciocínio.

## 1. Fontes oficiais a confirmar na auditoria

| Projeto | Fonte oficial a auditar | Observação |
|---|---|---|
| Freefall | `walidboulanouar/freefall` | upstream original; Windows/Linux em preview |
| Opensky | `saadkamal/opensky` | Windows/Mac/Linux, instalador assinado, ChatGPT/Gemini Live/local |
| Kitewake | `Aafimalek/kitewake` | fork Windows do Freefall, voz offline, plano ChatGPT via Codex |
| Nyx | `Kryzern/Nyx` | Windows + Gemini Live, cursor virtual, experimental |
| DeskDive | `lymvista/DeskDive` | Rust leve, Gemini Live/local, MCP |
| localdive | `EschatiaLabs/localdive` | pilha 100% local |
| iCode Dive | `icodehq/icode-dive` | voz para Claude Code, Codex e outros agentes |
| Dive Makeup | `web-casa/divemakeup` | somente leitura por padrão |
| Catálogo | `manuelpaulo/awesome-skydive-alternatives` | índice independente; estrela não é auditoria |

Regra: nenhum instalador de espelho, domínio parecido ou release fora do
repositório oficial entra em teste. Hash/assinatura conferidos antes de rodar.

## 2. Decisão prática: Windows primeiro

O escopo continua multiplataforma, mas a ordem de construção deve ser
**Windows primeiro**, porque é a plataforma do usuário inicial e onde a
concorrência oficial ainda é mais fraca fora do Skydive.

### MVP Windows demonstrável

1. Barra/HUD com estado visível: ouvindo, pensando, agindo, pausado, parado.
2. Microfone com sessão contínua opcional e indicador impossível de esconder.
3. Captura da janela ativa + UI Automation antes de visão computacional.
4. Ações mínimas: abrir app, focar janela, clicar por nome/coordenada,
   digitar, atalho, rolar e arrastar.
5. Confirmação local antes de enviar, apagar, pagar, logar ou mover arquivo.
6. `Esc Esc`, movimento brusco do mouse ou tecla humana pausam na hora.
7. Log local legível: pedido, observação resumida, ação, resultado, erro.
8. Cérebro plugável: Gemini Live para voz contínua; ChatGPT/Codex e Claude
   Code como planejadores/revisores; Ollama/VLM local como modo privado.
9. Teste de aceitação no Bloco de Notas e no navegador, sem salvar nem enviar.

> **Decisão de 22 dez 2026:** sem nenhum pagamento. Nos itens 5 e 8, pagar deixa de ser
> ação confirmável e fica sempre bloqueado; Gemini Live sai do MVP, com voz local no lugar.

### Fora do MVP

- Controle de celular, compras, login automático, envio sem confirmação,
  captura invisível, telemetria obrigatória e promessa de paridade Mac/Linux.

## 3. Cérebros e custos — matriz de decisão

> **Decisão de 22 dez 2026:** sem nenhum pagamento. Valem só ChatGPT/Codex e Claude Code pelos planos
> existentes, além do modelo local. Gemini Live e OpenRouter ficam como registro histórico.
> Regras em [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md).

| Cérebro | Melhor uso | Custo/limite a registrar |
|---|---|---|
| Gemini Live | ouvidos e boca em tempo real | centavos por minuto; faixa gratuita limitada e com uso de dados |
| ChatGPT/Codex | planejamento e construção | consome cota do plano; sem chave quando a rota oficial permitir |
| Claude Code | arquitetura, revisão e testes | consome cota do plano; não é voz contínua de desktop |
| OpenRouter gratuito | reserva | cota diária baixa; modelos variáveis |
| Ollama/VLM local | privacidade e offline | grátis, mais lento e dependente de hardware |

Nenhuma chave de API deve ser pedida em chat, gravada em repositório ou
embutida em instalador. Segredo fica no cofre do sistema operacional.

## 4. Nome e marca

`opensource-skydrive` descreve a inspiração, mas **SkyDrive** também foi nome
de produto da Microsoft e **Skydive** é o nome do recurso da OpenAI. Antes de
release público, escolher nome próprio e verificar marca, domínio e pacote.
O repositório pode manter o nome de pesquisa até essa decisão.

## 5. Licença do projeto

Ainda falta `LICENSE`. Decisão pendente do mantenedor:

- **MIT**: adoção máxima, pouca proteção contra fechamento por terceiros.
- **Apache-2.0**: adoção alta, com concessão de patentes e NOTICE.
- **GPL-3.0**: obriga derivados abertos, reduz adoção comercial.

Recomendação técnica: **Apache-2.0** para o núcleo, mantendo código GPL de
terceiros fora do core ou em processo separado devidamente licenciado.

## 6. Backlog inicial em issues

1. Escolher nome público e licença.
2. Definir schema de observação/ação/resultado e testes de contrato.
3. Protótipo Windows: captura + UIA + HUD Stop, sem input.
4. Política fail-closed e token de aprovação local.
5. Driver de input com takeover humano e freshness check.
6. Adaptador Gemini Live com indicador de compartilhamento. *(Suspenso em 22 dez 2026: sem API paga. No lugar, voz local.)*
7. Adaptador MCP/CLI para Codex e Claude Code.
8. Modo local Ollama/VLM e matriz de hardware.
9. Benchmark: alvo correto, latência de parada, stale bloqueado, custo/min.
10. Instalador assinado, checksums, SBOM e canal de atualização.

## 7. Critério de “funcionando”

Não basta vídeo bonito. Cada marco precisa de: teste repetível, log,
critério de aceite, modo de falha seguro e instrução de parada. A primeira
demonstração pública deve mostrar também uma recusa correta: pedir para
apagar/enviar e o sistema parar pedindo confirmação local.

## 8. Acessibilidade e português

- Interface e voz em português brasileiro desde o MVP.
- HUD legível, alto contraste, foco por teclado e textos de estado.
- Ditado e comandos não podem depender só de inglês.
- Toda ação visual importante precisa de equivalente textual no log.
