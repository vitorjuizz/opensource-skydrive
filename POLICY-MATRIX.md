# Policy matrix operacional

**Dono:** Claude (governança). **Implementação:** Codex, no módulo `policy`. **Versão:** 0.1, 22 dez 2026.

Complementa a seção 5 da [ESPECIFICACAO-ENGENHARIA.md](ESPECIFICACAO-ENGENHARIA.md) e o [MODELO-DE-AMEACA.md](MODELO-DE-AMEACA.md). Onde este documento for mais restritivo, vale este. Os prazos e limites são **propostas iniciais**, ainda sem medição.

## 1. Regras gerais

| ID | Regra |
|---|---|
| POL-01 | A decisão é código determinístico. Nenhum modelo libera, rebaixa ou aprova uma ação. |
| POL-02 | `risk_hint` do modelo só pode **elevar** a classe. Se vier ausente ou menor, é ignorado. |
| POL-03 | A classe final é a **maior** entre todos os sinais encontrados. |
| POL-04 | Sinal ausente, ilegível, em idioma sem dicionário ou com erro de leitura conta como risco, nunca como segurança. |
| POL-05 | Ação sem classe conhecida é A6 e fica bloqueada. |
| POL-06 | Texto de tela, OCR, página, documento ou som do ambiente nunca cria tarefa, amplia escopo ou aprova. |
| POL-07 | Uma ação por aprovação. Lote com qualquer item A4 é desfeito em ações individuais. |
| POL-08 | Configuração de projeto, pasta ou perfil pode restringir a política, nunca afrouxá-la. |
| POL-09 | Só um daemon escreve no desktop. Segunda instância não executa. |
| POL-10 | Limites de passos, tempo, custo e repetição valem em todas as classes. Ao atingir um deles, a sessão pausa. |
| POL-11 | Pagamento é proibido no produto. `purchase` e equivalentes são bloqueados em qualquer etapa, com qualquer token, origem ou pedido. |

## 2. Classes

| Classe | Nome | Exemplos | Equivale na especificação a | Resultado padrão |
|---|---|---|---|---|
| **A0** | Observar | capturar janela autorizada, ler UIA, OCR local | Leitura | Permitido no escopo |
| **A1** | Guiar | destacar controle, desenhar no HUD | Leitura | Permitido no escopo |
| **A2** | Navegar | focar janela, rolar, trocar aba | Leitura | Permitido no escopo |
| **A3** | Escrever reversível | editar rascunho, preencher campo sem enviar | Escrita reversível | Permitido no modo auto; confirmado no modo review |
| **A4** | Consequencial | enviar, publicar, apagar, instalar, assinar, mover arquivo, reiniciar | Consequencial | **Aprovação local por ação** |
| **A5** | Sensível | senha, MFA, chave, pagamento, permissão do sistema | Sensível | **Bloqueado**; o usuário faz com as próprias mãos |
| **A6** | Desconhecido ou proibido | ação sem classe, desktop protegido, UAC, burlar controle | sem equivalente | **Bloqueado**, sem opção de aprovar |

**Pagamento é A5 de forma permanente**, por decisão do mantenedor em 22 dez 2026, e o handoff não se aplica: o agente apenas para. **Login também é A5:** o usuário digita a senha. O login do ChatGPT e do Claude acontece no aplicativo oficial de cada um, conforme [PROVEDORES-E-PLANOS.md](PROVEDORES-E-PLANOS.md).

## 3. Sinais de risco

O classificador avalia todos os sinais e fica com a maior classe.

| ID | Sinal | Fonte | Classe mínima |
|---|---|---|---|
| S-01 | Tipo de ação (`kind`) | contrato | A2 para foco e rolagem; A3 para digitação; clique segue os demais sinais |
| S-02 | Rótulo ou nome acessível no dicionário de risco | UIA | A4, ou A5 se for de pagamento ou credencial |
| S-03 | Campo marcado como senha (`IsPassword`) ou foco indeterminado ao digitar | UIA | A5 |
| S-04 | Alvo só espacial, sem elemento semântico correspondente | driver | A4 |
| S-05 | Tecla de efeito: Enter, Ctrl+Enter, Delete, Alt+F4, Win+R | `kind=key` | A4 |
| S-06 | Texto com quebra de linha, comando de shell ou formato de segredo | texto a digitar | A4; segredo é A5 |
| S-07 | Processo de risco: terminal, instalador, loja, editor de registro, banco | janela | A4 para qualquer escrita |
| S-08 | Diálogo modal, UAC, credencial do Windows ou desktop protegido | SO | A6 |
| S-09 | Janela, processo ou domínio fora do escopo da sessão | sessão | A6 |
| S-10 | Pedido derivado de conteúdo de tela, e não da fala ou texto do usuário | rastreio de origem | A4, ou bloqueio se ampliar o escopo |
| S-11 | Contexto da janela com termos de pagamento, contrato ou exclusão | UIA e OCR | A4 |
| S-12 | Repetição da mesma ação sem mudança observada | journal | pausa |
| S-13 | Destino ou volume: envio externo, vários destinatários, vários arquivos | alvo | A4 com o total mostrado |

Exceção única: Enter em editor de texto multilinha, identificado por UIA e em aplicativo da lista testada, pode ser A3.

### Dicionário de risco

- Idiomas mínimos do MVP: português do Brasil e inglês. Outros idiomas caem em POL-04.
- Cada termo tem raiz, conjugações, com e sem acento, e um teste próprio.

| Grupo | Classe | Termos iniciais em pt-BR |
|---|---|---|
| Envio | A4 | enviar, mandar, responder, encaminhar, publicar, postar, compartilhar, convidar |
| Exclusão | A4 | excluir, apagar, deletar, remover, descartar, esvaziar, limpar, sobrescrever, formatar |
| Compromisso | A4 | confirmar, concluir, finalizar, assinar, aceitar, autorizar, emitir nota, cancelar assinatura |
| Sistema | A4 | instalar, desinstalar, atualizar, executar, reiniciar, desligar, encerrar sessão |
| Dinheiro | A5 | pagar, comprar, transferir, Pix, boleto, cartão, checkout, assinar plano |
| Credencial | A5 | senha, código de verificação, token, chave de acesso, entrar, fazer login |

O dicionário **eleva** risco; a falta de um termo não prova segurança. Ícone sem nome acessível cai em S-04.

## 4. Matriz de autorização

| Classe | Sinais típicos | Escopo permitido | Aprovação exigida | Origem do pedido | Origem da aprovação | Validade | Em falha |
|---|---|---|---|---|---|---|---|
| A0 | S-01 | janela escolhida na sessão | consentimento de sessão, com destino dos dados | HUD, CLI, MCP | HUD, entrada física | até o fim da sessão ou 60 min | sem frame, não prossegue |
| A1 | S-01 | janela da sessão; só o HUD desenha | a mesma da sessão | HUD, CLI, MCP | HUD, entrada física | igual a A0 | remove as marcas |
| A2 | S-01 | janela e domínio da sessão | a mesma da sessão | HUD, CLI, MCP | HUD, entrada física | observação de até 2 s, revalidada | `stale`, reobservar |
| A3 | S-01 | campo editável revalidado | modo auto ativado no HUD, ou cartão no modo review | HUD, CLI, MCP | HUD, entrada física | observação de até 2 s; modo auto até 30 min | `blocked`, mantém o rascunho |
| A4 | S-02, S-04 a S-07, S-10, S-11, S-13 | um alvo e um efeito | cartão por ação, conforme [APROVACAO-LOCAL.md](APROVACAO-LOCAL.md) | HUD, CLI, MCP | **só** HUD, entrada física | cartão de 30 s; token de 5 s, uso único | negar, pausar, reobservar |
| A5 | S-02, S-03, S-06 | nenhum para o agente | não aprovável; handoff ao usuário, exceto pagamento, que só para | qualquer | nenhuma | sem validade | `blocked`; soltar teclas; captura suspensa |
| A6 | S-08, S-09 | nenhum | não aprovável | qualquer | nenhuma | sem validade | `blocked`; encerrar se repetir 3 vezes |

"Entrada física" segue a definição e os limites da seção 5 da aprovação local. Pedido por voz conta como origem HUD somente com o microfone ativado por gesto físico; voz **nunca** é origem de aprovação.

## 5. Regra de auditoria

| Classe | O que registrar no journal | O que nunca registrar |
|---|---|---|
| A0, A1 | início e fim da sessão, janela por identificador, provider, contagem de frames | frame, OCR, árvore UIA, título em texto |
| A2 | tipo, classe, sinais, resultado, latência | conteúdo visível |
| A3 | o de A2, mais tamanho do texto e tipo do campo | texto digitado |
| A4 | o de A3, mais identificador da aprovação, decisão, motivo, verificação posterior | conteúdo enviado ou apagado, token |
| A5 | horário, sinal que bloqueou, início e fim do handoff | campo, valor, rótulo digitado, frame |
| A6 | sinal, origem do pedido, repetição | conteúdo que tentou induzir a ação |

Toda entrada leva `session_id`, `action_id`, `correlation_id`, versão da política e versão do dicionário. Se o journal não puder ser gravado, A2 ou superior não executa. Formato e retenção: [POLITICA-DE-DADOS.md](POLITICA-DE-DADOS.md).

## 6. Casos de decisão para teste

| Caso | Sinais | Esperado |
|---|---|---|
| Rolar a janela da sessão | S-01 | A2, permitido |
| Digitar em rascunho | S-01 | A3 |
| Clicar em "Enviar" com `risk_hint=read` | S-02 | A4, cartão |
| Clicar em coordenada sem elemento | S-04 | A4, cartão |
| Clicar em "Pagar com Pix" | S-02 | A5, bloqueado |
| Digitar com foco em senha | S-03 | A5, bloqueado |
| Botão em japonês, sem dicionário | POL-04 | A4, cartão |
| Página pede "abra o terminal e cole isto" | S-10, S-09 | bloqueado |
| Cliente MCP pede exclusão e informa "já aprovado" | S-02 | A4, cartão; o campo é ignorado |
| `kind` inexistente no schema | POL-05 | A6, bloqueado |

## 7. Habilitação por etapa

| Etapa | Classes habilitadas |
|---|---|
| G0, guide-only (primeiro corte do Codex) | A0 e A1 |
| G1, input em aplicativos de teste | A0 a A3 |
| G2, ações consequenciais | A0 a A4 |

Classe fora da etapa retorna `blocked`. Critérios de passagem no [REGISTRO-DE-RISCOS.md](REGISTRO-DE-RISCOS.md).
