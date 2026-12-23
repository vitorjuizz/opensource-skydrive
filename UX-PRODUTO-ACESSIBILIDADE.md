# UX, produto, acessibilidade, voz e comunicação

Documento complementar de experiência do usuário para um agente de desktop
**local-first**, simples, calmo e confiável, em **português brasileiro**.

Este documento não altera arquitetura, regras de segurança nem código técnico
já definidos em [README.md](README.md), [ARQUITETURA.md](ARQUITETURA.md),
[ESPECIFICACAO-ENGENHARIA.md](ESPECIFICACAO-ENGENHARIA.md),
[MODELO-DE-AMEACA.md](MODELO-DE-AMEACA.md) e
[TRIAGEM-CODEX-CLAUDE-MUSE.md](TRIAGEM-CODEX-CLAUDE-MUSE.md).
Ele traduz essas decisões para o que a pessoa vê, ouve, entende e controla.

Não imita marca, identidade visual, textos ou assets do Skydive/ChatGPT.
Não esconde atividade em segundo plano. Não permite aprovação remota
automática. Toda ação consequencial continua exigindo aprovação local,
explícita, de uso único e dentro do prazo, conforme o modelo de segurança.

## 1. Promessa de experiência

Em qualquer momento, em menos de **5 segundos**, a pessoa deve conseguir
responder:

1. **O que o agente está vendo?** App, janela ou área compartilhada.
2. **O que ele vai fazer agora?** Próxima ação em linguagem simples.
3. **Ele pode agir ou só mostrar?** Modo atual: guiar, agir com aprovação
   ou agir em tarefas reversíveis permitidas.
4. **Como eu paro?** Botão **Parar** sempre visível e `Esc Esc`.
5. **O que já aconteceu?** Última ação e resultado, sem jargão.

Se uma tela não responde a essas cinco perguntas, ela não está pronta.

### Princípios de UX

- **Calma antes de velocidade.** Nada pisca, pula ou fala sem necessidade.
- **Uma sessão, vários canais.** Texto, voz e botões pertencem à mesma
  tarefa; trocar de canal não cria tarefa duplicada.
- **Mostrar antes de agir.** Sempre que houver dúvida, o agente aponta,
  explica e espera.
- **Parar é fácil e sem punição.** Parar não gera culpa, perda escondida nem
  texto manipulativo.
- **Sem surpresa.** Compartilhamento de tela, microfone, envio de dados e
  ação consequencial são anunciados antes e durante.
- **Local primeiro na linguagem.** Dizer onde algo fica: “neste computador”,
  “vai para o serviço escolhido” ou “não saiu deste computador”.
- **Erro é informação, não fracasso.** Explicar o que mudou, o que não foi
  feito e quais são as opções seguras.
- **Acessibilidade é o fluxo principal.** Teclado, leitor de tela, alto
  contraste, escala alta e redução de movimento não são modos inferiores.

## 2. Modelo mental para o usuário

Usar três modos com nomes simples:

| Modo | Nome na interface | O que significa |
|---|---|---|
| Guide | **Só mostrar** | Aponta e explica. Não clica, não digita, não altera. |
| Review | **Pedir antes de agir** | Propõe cada ação relevante e espera aprovação local. |
| Auto reversível | **Agir no que dá para desfazer** | Executa apenas ações reversíveis dentro do escopo escolhido; para e pede aprovação no restante. |

O modo inicial recomendado é **Só mostrar**. A pessoa pode mudar de modo a
qualquer momento. Mudar para um modo mais autônomo nunca aprova
retroativamente uma ação pendente.

### Escopo visível

O HUD mostra sempre um destes escopos:

- “Vendo: janela **Bloco de Notas — rascunho**”
- “Vendo: janela **Navegador — página de exemplo**”
- “Vendo: **tela inteira**”
- “Não estou vendo sua tela”
- “Microfone ligado” ou “Microfone desligado”

Se o escopo mudar, o HUD anuncia antes da próxima observação:
“Agora vou ver a janela **Planilha — orçamento**.”

## 3. Fluxos completos

### 3.1 Primeira execução e permissões

Objetivo: a pessoa entende o que o agente pode ver e fazer antes de conceder
qualquer permissão. Nenhuma permissão é pedida em bloco sem explicação.

#### Passo a passo

1. **Boas-vindas curta**
   - Título: “Um ajudante que vê só o que você mostrar”
   - Texto: “Você escolhe a janela, o modo e quando parar. Nada é enviado
     para fora deste computador sem você escolher um serviço.”
   - Botões: **Começar no modo Só mostrar**, **Ver como funciona**,
     **Agora não**.

2. **Escolher idioma e acessibilidade**
   - Idioma inicial: português brasileiro.
   - Perguntar de forma opcional: tamanho do texto, contraste, redução de
     movimento, legendas da voz e leitura em voz alta das respostas.
   - Respeitar configurações já definidas no sistema operacional.
   - Botões: **Continuar**, **Usar configurações do sistema**.

3. **Explicar permissões uma a uma**
   Para cada permissão, mostrar: para que serve, quando é usada, o que
   acontece se negar e como revogar depois.

   | Permissão | Explicação simples | Se negar |
   |---|---|---|
   | Ver janela/tela | “Para encontrar botões e textos na janela que você escolher.” | Só conversa por texto; não guia nem age na tela. |
   | Acessibilidade/controles | “Para saber o nome dos botões e campos, sem depender só da imagem.” | Pode mostrar menos precisão; ações ficam limitadas ou indisponíveis. |
   | Mouse e teclado | “Para clicar e digitar somente no modo que você permitir.” | Permanece em **Só mostrar**. |
   | Microfone | “Para ouvir seus pedidos quando você ligar o microfone.” | Usa texto normalmente. |
   | Serviço de IA externo | “Para enviar o pedido e, se você permitir, a imagem da janela escolhida ao serviço selecionado.” | Usa opção local, se disponível, ou não inicia tarefa que dependa de serviço externo. |

4. **Escolher onde a IA roda**
   - Opções apresentadas sem promessa falsa:
     - **Neste computador** — “Mais privado. Pode ser mais lento ou limitado.”
     - **Serviço que eu escolher** — “Pode ser mais capaz. Mostraremos o que
       será enviado antes de começar.”
   - Se nenhum modelo local estiver pronto, dizer isso claramente e oferecer
     configurar depois, sem bloquear a explicação do produto.

5. **Escolher janela inicial**
   - Lista de janelas com nome do app e título.
   - Opção separada e menos destacada: **Tela inteira**.
   - Aviso quando houver janela sensível provável: “Esta janela pode conter
     informações pessoais. Você pode escolher outra ou continuar em Só
     mostrar.” Não afirmar certeza sobre o conteúdo.

6. **Teste seguro**
   - O agente aponta um elemento inofensivo e diz: “Estou vendo o botão
     **Salvar**. No modo Só mostrar, eu não vou clicar.”
   - A pessoa testa **Parar** e `Esc Esc`.
   - Só depois oferecer **Pedir antes de agir**.

7. **Resumo final da configuração**
   - “Modo: Só mostrar. Vendo: Bloco de Notas — rascunho. Microfone:
     desligado. IA: neste computador. Registro local: ligado/desligado.”
   - Botões: **Começar**, **Mudar escolhas**.

#### Regras do fluxo

- Negar uma permissão não encerra o produto nem gera insistência repetida.
- Permissão concedida no sistema não significa consentimento permanente para
  toda tarefa; o escopo continua visível e revogável.
- Senha, código de verificação, dado financeiro ou médico nunca são pedidos
  pelo fluxo de boas-vindas.
- Se uma permissão faltar no meio de uma tarefa, pausar e explicar a opção
  segura: continuar só mostrando, escolher outra janela ou encerrar.

### 3.2 Tarefa por texto

1. A pessoa escreve o pedido em linguagem comum.
   - Exemplo: “Abra o rascunho e corrija o título para Reunião de amanhã.”
2. O HUD confirma entendimento em uma frase:
   - “Entendi: corrigir o título no Bloco de Notas. Vou observar a janela
     antes de propor qualquer alteração.”
3. Estado muda para **Observando** e depois **Planejando**.
4. O plano aparece em passos curtos, sem expor raciocínio interno:
   - “1. Encontrar o título. 2. Mostrar a alteração. 3. Pedir aprovação se
     for salvar ou enviar.”
5. Cada ação relevante é anunciada antes:
   - “Vou selecionar o título atual.”
6. Depois da ação, estado **Verificando**:
   - “Conferindo se o título mudou.”
7. Resultado:
   - “Pronto. O título agora é **Reunião de amanhã**. Não salvei o arquivo.”
8. A pessoa pode responder no mesmo campo: “desfaça”, “continue”, “pare” ou
   corrigir o pedido. A correção entra na mesma sessão.

#### Regras do fluxo

- Enter envia; Shift+Enter quebra linha, com essa informação acessível.
- O campo de texto não perde o conteúdo se a tarefa pausar ou der erro.
- Pedido ambíguo gera uma pergunta curta com opções concretas, não uma ação
  adivinhada.
- Se o pedido contiver segredo colado por engano, avisar e não repetir o
  segredo no HUD, na voz ou no relatório.

### 3.3 Tarefa por voz

1. A pessoa toca em **Falar** ou usa o atalho configurado.
2. Antes de abrir o microfone, o HUD mostra:
   - “Microfone vai ligar. Você pode falar e interromper a qualquer momento.”
3. Estado **Ouvindo**, com indicador visual e textual. Legenda parcial pode
   aparecer, marcada como “ouvindo…”, sem tratar texto parcial como ordem.
4. Ao fim da frase, mostrar a transcrição final para conferência rápida:
   - “Você disse: ‘mostre onde fica o botão de exportar’.”
5. Se houver baixa confiança ou ambiguidade:
   - “Ouvi ‘exportar’ ou ‘importar’? Toque na opção certa ou repita.”
   - Não executar ação consequencial com base em transcrição incerta.
6. Durante a execução, a pessoa pode falar por cima:
   - “para”, “espera”, “não esse”, “volta”, “mostra de novo”.
   - **Parar** e `Esc Esc` têm prioridade sobre qualquer fala do agente.
7. Respostas faladas são curtas. Detalhes longos vão para texto/legenda.
8. Ao desligar: “Microfone desligado.” O indicador some e o estado volta ao
   anterior seguro, normalmente **Pausado** ou aguardando novo pedido.

#### Regras do fluxo

- Microfone contínuo só com escolha explícita, indicador permanente e forma
  visível de desligar.
- Nunca fingir que está ouvindo quando o microfone está desligado.
- Voz não aprova ação consequencial sozinha. Aprovação exige card local e
  interação física válida, conforme o modelo de segurança.
- Não usar voz de pessoa real nem imitar assistente conhecido.
- Oferecer velocidade, volume e desligar respostas faladas sem desligar
  legendas.

### 3.4 Modo guide: “me mostre, não clique”

Nome na interface: **Só mostrar**.

1. A pessoa pede: “Me mostre onde exporto este arquivo. Não clique.”
2. HUD confirma: “Modo Só mostrar. Vou apontar e explicar. Não vou clicar
   nem digitar.”
3. O agente observa a janela escolhida.
4. Um contorno e um rótulo aparecem perto do alvo, sem cobrir o alvo:
   - “1. Menu **Arquivo**”
   - Depois da pessoa abrir o menu: “2. **Exportar como PDF**”
5. O agente espera a pessoa agir. Se a tela mudar, observa de novo antes de
   apontar o próximo passo.
6. Se não encontrar: “Não encontrei um botão chamado Exportar nesta janela.
   Posso mostrar os menus visíveis ou você pode abrir outro app.”
7. Encerramento: “Mostrei o caminho. Não cliquei em nada.”

#### Regras do fluxo

- Ponteiro do agente é visual e diferente do cursor da pessoa; não toma o
  mouse.
- Realce não pode esconder texto, botão ou foco do teclado.
- Se a pessoa pedir “clica aí” estando em Só mostrar, perguntar:
  “Você quer mudar para **Pedir antes de agir**? Eu ainda vou mostrar a ação
  e esperar sua aprovação.” Não mudar silenciosamente.

### 3.5 Tarefa com aprovação

1. O agente observa e planeja.
2. Antes da ação consequencial, para e muda para **Aguardando aprovação**.
3. Mostra card local com ação, alvo, consequência, contexto e tempo restante.
4. A pessoa escolhe **Permitir uma vez** ou **Negar**.
5. Se permitir, o agente revalida janela/alvo. Se algo mudou, não executa e
   explica: “A janela mudou desde o pedido. Não fiz nada. Vou observar de
   novo.”
6. Se negar ou o tempo acabar, nada é executado. Estado **Pausado** com
   opções: **Mostrar outra forma**, **Continuar sem essa ação**, **Encerrar**.
7. Após executar, verifica e relata o efeito real, não apenas “feito”.

Aprovação vale uma vez, para aquela ação, alvo e contexto. Não vira
permissão permanente, não vale para outra janela e não pode ser dada por
outro app, API, automação ou aprovação remota automática.

### 3.6 Takeover humano

Takeover é a pessoa reassumindo mouse, teclado ou foco.

1. Ao detectar input físico relevante, o agente para de agir imediatamente.
2. Libera botões/teclas e cancela ação pendente que ainda não começou.
3. HUD muda para **Pausado**:
   - “Você assumiu o controle. Pausei e não vou agir até você pedir para
     continuar.”
4. Se a interrupção ocorrer durante digitação/arrasto, informar o ponto:
   - “Parei durante a digitação. O texto parcial continua visível para você
     revisar.”
5. Opções: **Continuar daqui**, **Mostrar o que falta**, **Encerrar tarefa**.
6. Ao continuar, observar de novo. Nunca repetir automaticamente a última
   ação nem presumir que a tela continua igual.

`Esc Esc` e o botão **Parar** encerram a atuação da sessão atual de forma
imediata. O relatório deve dizer o que foi feito antes da parada e o que não
foi feito.

### 3.7 Pausa, erro, retomada e relatório final

#### Pausa

- Causas: pedido da pessoa, takeover, aprovação negada/expirada, janela
  trocada, permissão ausente, ambiguidade ou limite atingido.
- Mensagem padrão: “Pausado. Não estou agindo. Última ação concluída:
  **selecionei o título**. Próximo passo sugerido: **mostrar a alteração**.”
- Opções sempre visíveis: **Continuar**, **Só mostrar**, **Encerrar**.

#### Erro

Toda mensagem de erro responde:

1. O que aconteceu.
2. O que não foi feito.
3. Se algo foi alterado.
4. Qual é a opção segura.

Exemplos:

- “A janela mudou antes do clique. **Não cliquei.** Posso observar de novo
  ou encerrar.”
- “Não consegui confirmar se o arquivo foi salvo. **Não vou tentar de novo
  sozinho.** Confira o título da janela ou peça para eu mostrar onde olhar.”
- “O serviço escolhido não respondeu. Sua tarefa ficou pausada neste
  computador. Nada novo foi enviado depois do erro.”

Evitar códigos, nomes de exceção e culpa: nada de “erro fatal”, “você fez
errado” ou “tente novamente” sem explicar o risco.

#### Retomada

1. Mostrar resumo do ponto de parada.
2. Confirmar escopo atual: janela, modo, microfone e serviço/local.
3. Observar de novo e invalidar propostas antigas.
4. Se o contexto mudou, apresentar novo plano curto.
5. Só agir depois de nova validação e, quando exigido, nova aprovação.

#### Relatório final

Ao concluir, pausar por erro ou encerrar, mostrar relatório curto:

- **Pedido:** corrigir o título do rascunho.
- **Resultado:** concluído / pausado / não concluído.
- **Feito:** selecionei e alterei o título.
- **Não feito:** não salvei, não enviei, não apaguei nada.
- **Aprovações:** nenhuma / 1 aprovação local para enviar.
- **Dados:** ficou neste computador / foi usado o serviço escolhido.
- **Próximo passo opcional:** salvar o arquivo, se você quiser.

Botões: **Copiar resumo**, **Ver detalhes locais**, **Nova tarefa**,
**Encerrar**. Detalhes não repetem segredos nem conteúdo sensível por padrão.

## 4. HUD

### 4.1 Anatomia

O HUD é uma faixa ou painel compacto, movível, que não rouba foco por padrão.

```text
┌──────────────────────────────────────────────────────────────┐
│ ● Observando   Vendo: Bloco de Notas — rascunho   [Parar]    │
│ Vou encontrar o título. Ainda não vou alterar nada.          │
│ Modo: Só mostrar   Microfone: desligado   [Detalhes]         │
└──────────────────────────────────────────────────────────────┘
```

Elementos obrigatórios:

- estado atual com ícone, texto e forma, não só cor;
- escopo sendo visto ou “Não estou vendo sua tela”;
- próxima ação em uma frase;
- modo atual;
- microfone ligado/desligado;
- botão **Parar** sempre visível;
- acesso a detalhes e relatório;
- indicação de serviço externo quando dados puderem sair do computador.

### 4.2 Posição e comportamento

- Nasce em canto que não cubra o centro da janela alvo.
- Se o alvo estiver sob o HUD, o HUD se desloca ou reduz para uma faixa,
  anunciando a mudança sem roubar foco.
- Não segue o cursor da pessoa nem persegue o alvo.
- Pode ser movido e recolhido para uma pílula de estado, mas **Parar**
  continua visível mesmo recolhido.
- Não abre por cima de card de aprovação do sistema nem imita janela do
  sistema operacional.
- Em vários monitores, fica no monitor da janela compartilhada, salvo escolha
  da pessoa.
- Em escala alta, quebra em duas linhas antes de cortar texto ou esconder
  **Parar**.

### 4.3 Estados do HUD

Cores abaixo são ênfases semânticas, não identidade final. Devem respeitar
tema do sistema, alto contraste e daltonismo. Ícone, texto e padrão visual
acompanham sempre a cor.

| Estado | Mensagem curta | Cor/ênfase | Ação disponível | Comportamento acessível |
|---|---|---|---|---|
| **Ouvindo** | “Ouvindo você. Pode interromper.” | Azul ou cor de foco; anel/pontos de áudio sem piscar rápido | **Parar de ouvir**, **Parar** | Anúncio educado ao ligar/desligar; legenda da transcrição; sem repetir cada palavra no leitor de tela |
| **Observando** | “Observando **Bloco de Notas**. Ainda não vou agir.” | Neutro com olho/retângulo; borda calma | **Parar**, **Trocar janela** | Anuncia mudança de escopo; nome da janela disponível em texto |
| **Planejando** | “Pensando nos próximos passos.” | Neutro/roxo suave; progresso indeterminado lento ou estático | **Parar**, **Ver pedido** | Não anuncia cada etapa interna; atualiza se passar de alguns segundos |
| **Aguardando aprovação** | “Preciso da sua aprovação para continuar.” | Âmbar; borda reforçada e ícone de mão/pausa | **Revisar ação**, **Negar**, **Parar** | Card recebe foco apenas por ação da pessoa ou atalho; título e consequência são lidos primeiro |
| **Agindo** | “Clicando em **Exportar**.” | Verde-azulado; seta/ponteiro e verbo no gerúndio | **Parar** | Anuncia ação relevante antes/depois, sem narrar micro-movimentos |
| **Verificando** | “Conferindo se funcionou.” | Neutro/azul; lupa ou marca de conferência | **Parar** | Resultado anunciado uma vez: confirmado, não confirmado ou incerto |
| **Pausado** | “Pausado. Não estou agindo.” | Cinza/âmbar suave; ícone de pausa | **Continuar**, **Só mostrar**, **Encerrar** | Motivo da pausa e último passo ficam legíveis e navegáveis |
| **Concluído** | “Pronto. Título alterado. Não salvei.” | Verde; marca de verificação | **Ver resumo**, **Nova tarefa** | Resumo final anunciado; foco não é roubado |
| **Erro** | “Não consegui confirmar. Não tentei de novo.” | Vermelho apenas como ênfase; ícone de alerta e texto claro | **Mostrar opções seguras**, **Encerrar** | Erro anunciado com o que não foi feito; detalhes técnicos ficam recolhidos |

### 4.4 Microcopy de transição

- Observando → Planejando: “Vi a janela. Vou preparar os passos.”
- Planejando → Aguardando aprovação: “Antes de agir, preciso mostrar o que
  vai acontecer.”
- Agindo → Verificando: “Ação feita. Vou conferir o resultado.”
- Verificando → Pausado: “Não consegui confirmar. Pausei para você decidir.”
- Qualquer estado → Pausado por takeover: “Você assumiu. Pausei.”
- Qualquer estado → Concluído: resultado concreto + limite importante:
  “Mensagem preparada. **Não enviei.**”

## 5. Card de aprovação local

### 5.1 Estrutura

```text
┌──────────────────────────────────────────────────────────────┐
│ ENVIAR MENSAGEM                                              │
│                                                              │
│ Ação: enviar a mensagem preparada                            │
│ Para: Ana Souza                                              │
│ No app: Mensagens — conversa com Ana Souza                   │
│ Consequência: Ana poderá ler a mensagem. Não dá para         │
│ desfazer depois do envio.                                    │
│ Contexto: você pediu “prepare e me mostre antes de enviar”.  │
│ Tempo para decidir: 30 segundos                              │
│                                                              │
│ [ Negar ]                         [ Permitir uma vez ]       │
│ Se o tempo acabar, nada será enviado.                        │
└──────────────────────────────────────────────────────────────┘
```

Campos obrigatórios:

- **Tipo em destaque:** enviar, apagar, instalar, publicar,
  alterar permissão, mover arquivo ou outra ação sensível.
- **Ação proposta:** verbo + objeto, sem eufemismo.
- **Alvo:** pessoa, arquivo, item, valor, app e janela, conforme o caso.
- **Consequência:** o que muda, quem é afetado e se dá para desfazer.
- **Contexto:** pedido original resumido e por que a aprovação é necessária.
- **Tempo restante:** contagem legível, sem urgência manipulativa. São 30 s,
  ou até 120 s com o ajuste de acessibilidade, conforme
  [APROVACAO-LOCAL.md](APROVACAO-LOCAL.md).
- **Permitir uma vez** e **Negar**, com peso visual equilibrado.
- Frase de segurança: “Se você negar ou o tempo acabar, nada será feito.”

### 5.2 Como deixar o tipo de ação evidente

| Tipo | Título do card | Consequência mínima a mostrar |
|---|---|---|
| Envio | **Enviar mensagem/e-mail** | Destinatário, app, prévia resumida e se pode desfazer |
| Exclusão | **Apagar item** | Nome, local, quantidade, lixeira/recuperação e irreversibilidade |
| Compra ou pagamento | **Pagamentos não são feitos por aqui** | Não é card de aprovação: só informa o bloqueio. “Não faço compras nem pagamentos. Parei aqui e nada foi pago.” Botões: **Entendi** e **Encerrar tarefa** |
| Instalação | **Instalar programa** | Nome, origem, permissões relevantes e reinício, se houver |
| Publicação | **Publicar conteúdo** | Onde será visível, para quem e prévia |
| Alteração sensível | **Alterar configuração/permissão** | Valor atual, novo valor e quem ganha/perde acesso |
| Arquivo | **Mover/substituir arquivo** | Origem, destino, conflito e possibilidade de desfazer |
| Login/senha | **Você precisa fazer esta parte** | Não pedir senha no card; pausar e entregar o controle à pessoa |

### 5.3 Regras do card

- Nunca usar “OK”, “Continuar” ou “Sim” como botão principal de ação
  consequencial. O botão diz o que autoriza: **Permitir enviar uma vez**,
  **Permitir apagar uma vez**, **Permitir instalar uma vez**.
- **Negar** não é escondido, menor, cinza ilegível ou formulado como perda:
  nada de “Não, prefiro perder esta oportunidade”.
- Não pré-selecionar **Permitir**. Enter acidental não aprova.
- Foco inicial seguro: título do card ou **Negar**, conforme teste com leitor
  de tela; nunca **Permitir** por padrão.
- Tempo restante não acelera, não pisca e não usa contagem regressiva
  sonora. Ao expirar, negar por padrão.
- Se janela, alvo, valor, destinatário ou conteúdo mudarem, invalidar o card
  e mostrar novo card somente após nova observação.
- Card não pede senha, código, número completo de cartão ou chave.
- Aprovação por voz, outro app, API, automação ou clique sintético não vale.
- Depois de permitir, mostrar “Aprovação usada uma vez para **enviar a
  mensagem para Ana Souza**.” Depois de negar: “Você negou. Nada foi
  enviado.”

## 6. Regras de interação

1. **Stop sempre visível.** Botão **Parar**, `Esc Esc` e takeover físico
   funcionam em todos os estados.
2. **HUD não cobre alvo nem rouba foco.** Se cobrir, ele se move/reduz; se
   precisar de foco, pede por atalho ou clique da pessoa.
3. **Texto e voz são a mesma sessão.** Histórico, plano, pausa e relatório
   são compartilhados.
4. **Linguagem clara, sem jargão.** Preferir “janela”, “botão”, “arquivo”,
   “enviar” e “apagar” a termos internos. Termo técnico só em detalhes.
5. **Nunca confirmação manipulativa.** Sem urgência falsa, culpa, botão
   escondido, dupla negação ou benefício inventado.
6. **Entendimento em menos de 5 segundos.** Estado, escopo, próxima ação e
   Parar aparecem sem abrir detalhes.
7. **Nada em segundo plano escondido.** Se observa, ouve, processa ou aguarda
   serviço externo, o HUD diz.
8. **Uma pergunta por vez.** Quando faltar informação, perguntar o mínimo
   necessário e oferecer opções concretas.
9. **Correção é bem-vinda.** “Não esse”, “volta” e “muda o plano” pausam a
   ação e atualizam a mesma tarefa.
10. **Não declarar sucesso sem verificar.** Resultado incerto vira pausa com
    explicação, não “pronto”.
11. **Privacidade visível.** Mostrar “neste computador” ou o nome do serviço
    externo escolhido antes de enviar dados.
12. **Sem antropomorfismo enganoso.** O agente pode ser cordial, mas não
    finge emoção, memória humana ou certeza que não tem.

## 7. Acessibilidade

### 7.1 Teclado

- Todos os controles do HUD e do card são alcançáveis por teclado.
- Atalhos configuráveis e exibidos nas configurações:
  - parar: `Esc Esc` sempre, além de atalho opcional;
  - abrir/fechar HUD;
  - falar/parar de ouvir;
  - revisar aprovação pendente;
  - negar aprovação pendente.
- Foco visível com contorno forte, nunca só mudança sutil de cor.
- Ordem de foco lógica: estado/resumo → ação principal segura → Negar →
  Permitir uma vez → Parar, ajustada por teste de usabilidade.
- HUD não captura Tab da janela alvo enquanto a pessoa trabalha nela.
- Atalhos não conflitam silenciosamente com o app alvo; conflitos são
  mostrados e podem ser trocados.

### 7.2 Leitores de tela

- Nome acessível completo: “Parar agente”, “Permitir enviar uma vez”,
  “Negar envio”, “Modo Só mostrar”.
- Mudanças importantes usam anúncio educado; erro e aprovação usam anúncio
  prioritário, sem interromper repetidamente.
- Não anunciar coordenadas, pixels, IDs internos ou cada movimento do
  ponteiro.
- Alvo descrito por função e nome: “botão Exportar como PDF, no menu
  Arquivo”.
- Relatório final disponível como texto navegável por títulos e listas.
- Transcrição de voz e respostas faladas têm equivalente em texto.

### 7.3 Visão, contraste e escala

- Respeitar tema claro/escuro e alto contraste do sistema.
- Contraste mínimo alvo: WCAG 2.2 AA para texto e controles.
- Nenhum estado depende apenas de cor: ícone, texto, borda ou padrão mudam
  junto.
- Funcionar com escala de texto/interface de pelo menos 200% sem esconder
  **Parar**, **Negar** ou consequência da ação.
- Realce de alvo com contorno espesso e rótulo; não usar apenas brilho ou
  transparência.
- Evitar texto sobre imagem da tela sem fundo sólido legível.

### 7.4 Movimento e tempo

- Respeitar redução de movimento do sistema.
- Sem animações de perseguição, pulso rápido, tremor ou zoom automático.
- Transições curtas podem ser desligadas; estado continua claro sem animação.
- Tempo de aprovação suficiente para leitura e leitor de tela; expiração
  nega com segurança e permite pedir nova revisão.
- Nenhuma ação exige reação rápida da pessoa para evitar dano; o padrão
  seguro é não agir.

### 7.5 Voz, audição e fala

- Legendas para tudo que o agente fala.
- Transcrição visível do que foi entendido.
- Alternativa completa por texto para quem não pode ou não quer falar.
- Não exigir pronúncia específica; oferecer opções quando houver ambiguidade.
- Sons de estado são opcionais, curtos e nunca o único sinal.
- Velocidade e volume da voz ajustáveis; silêncio é uma opção respeitada.

### 7.6 Cognição e linguagem

- Frases curtas, uma ideia por vez.
- Números, valores e destinatários repetidos no card de aprovação.
- Evitar metáforas de produto e termos como “harness”, “grounding”,
  “provider”, “token” e “stale” na interface principal.
- Em detalhes, traduzir: “a tela mudou” em vez de “observação obsoleta”;
  “serviço escolhido” em vez de “provider”.
- Permitir reler o pedido, o plano e o relatório sem reiniciar a tarefa.

## 8. Wireframes textuais e Mermaid

### 8.1 Primeira execução

```text
┌──────────────────────────────────────────────┐
│ Um ajudante que vê só o que você mostrar     │
│                                              │
│ Você escolhe a janela, o modo e quando       │
│ parar. Começamos em Só mostrar: aponto e     │
│ explico, sem clicar.                         │
│                                              │
│ [ Ver como funciona ] [ Começar ]            │
│ Agora não                                    │
└──────────────────────────────────────────────┘
```

### 8.2 HUD em tarefa

```text
┌──────────────────────────────────────────────────────────────┐
│ ◉ Agindo   Vendo: Editor — contrato.docx        [ Parar ]    │
│ Vou selecionar o título. Ainda não vou salvar.               │
│ Modo: Pedir antes de agir   Microfone: desligado            │
└──────────────────────────────────────────────────────────────┘
```

### 8.3 Modo Só mostrar

```text
        ┌────────────────────┐
        │ 1. Menu Arquivo    │
        └─────────┬──────────┘
                  ↓
              [ Arquivo ]  [ Editar ]  [ Exibir ]

HUD: Só mostrar. Não vou clicar. Abra Arquivo quando estiver pronto.
```

### 8.4 Fluxo principal

```mermaid
flowchart TD
    A["Pessoa pede por texto ou voz"] --> B["Confirmar entendimento e escopo"]
    B --> C["Observar janela escolhida"]
    C --> D["Planejar próximos passos"]
    D --> E{"Modo Só mostrar?"}
    E -->|Sim| F["Apontar e explicar sem agir"]
    F --> G["Esperar pessoa agir ou pedir novo passo"]
    G --> C
    E -->|Não| H{"Ação consequencial ou sensível?"}
    H -->|Sim| I["Card de aprovação local"]
    I -->|Permitir uma vez| J["Revalidar janela e alvo"]
    I -->|Negar ou expirar| K["Pausar sem executar"]
    H -->|Não, reversível no escopo| J
    J -->|Contexto mudou| K
    J -->|Contexto válido| L["Agir uma etapa"]
    L --> M["Verificar resultado"]
    M -->|Confirmado e há próximo passo| C
    M -->|Confirmado e terminou| N["Relatório final"]
    M -->|Incerto ou erro| K
    K --> O{"Pessoa decide"}
    O -->|Continuar| C
    O -->|Só mostrar| F
    O -->|Encerrar| N
```

### 8.5 Takeover e parada

```mermaid
stateDiagram-v2
    [*] --> Observando
    Observando --> Planejando
    Planejando --> AguardandoAprovacao: ação consequencial
    Planejando --> Agindo: ação permitida
    AguardandoAprovacao --> Agindo: permitir uma vez e revalidar
    AguardandoAprovacao --> Pausado: negar ou expirar
    Agindo --> Verificando
    Verificando --> Observando: próximo passo
    Verificando --> Concluido: efeito confirmado
    Verificando --> Pausado: resultado incerto
    Observando --> Pausado: takeover humano
    Planejando --> Pausado: takeover humano
    AguardandoAprovacao --> Pausado: takeover humano
    Agindo --> Pausado: input físico ou Parar
    Pausado --> Observando: continuar e observar de novo
    Pausado --> Concluido: encerrar com relatório
    Concluido --> [*]
```

### 8.6 Aprovação

```mermaid
sequenceDiagram
    participant Pessoa
    participant HUD
    participant Agente
    Agente->>HUD: Propõe ação com alvo e consequência
    HUD->>Pessoa: Mostra card local com tempo restante
    alt Permitir uma vez
        Pessoa->>HUD: Confirma fisicamente
        HUD->>Agente: Aprovação válida só para esta ação
        Agente->>Agente: Revalida janela, alvo e contexto
        alt Contexto válido
            Agente->>HUD: Executa e verifica
            HUD->>Pessoa: Relata efeito confirmado
        else Contexto mudou
            Agente->>HUD: Não executa
            HUD->>Pessoa: Explica mudança e pausa
        end
    else Negar ou tempo acabar
        Pessoa->>HUD: Nega ou não decide
        HUD->>Pessoa: Nada foi feito
    end
```

## 9. Decisões de UX

1. **Começar em Só mostrar.** Confiança nasce de ver o agente apontar sem
   tocar.
2. **Parar é controle principal, não emergência escondida.** Fica visível em
   todos os estados, inclusive HUD recolhido.
3. **Aprovação é específica e de uso único.** Botão nomeia a ação; negar e
   expirar têm o mesmo resultado seguro: nada acontece.
4. **Voz não aprova consequência.** Falar pode pedir, corrigir e parar; o
   card local decide envio, exclusão, instalação e alteração sensível.
   Pagamento é sempre bloqueado.
5. **Escopo sempre nomeado.** App/janela ou tela inteira aparecem no HUD;
   microfone e serviço externo também.
6. **Uma sessão para texto e voz.** Trocar de canal não duplica tarefa nem
   perde contexto.
7. **Erro pausa e explica o que não foi feito.** Incerteza nunca vira
   sucesso nem tentativa automática repetida.
8. **Retomada observa de novo.** Continuar não repete a última ação.
9. **Relatório final separa feito e não feito.** Especialmente salvar,
   enviar, apagar e instalar.
10. **Acessibilidade define o desenho.** Cor nunca é o único sinal; teclado,
    leitor de tela, escala alta e redução de movimento são requisitos de
    aceite.
11. **Português brasileiro simples.** Microcopy usa verbos concretos e evita
    jargão técnico na superfície principal.
12. **Sem imitação de produto conhecido.** Nome, visual, voz, textos e
    gestos devem ser próprios.

## 10. Dúvidas abertas

1. Qual será o nome público do produto e sua identidade própria?
2. O HUD inicial será faixa inferior, painel lateral ou pílula expansível em
   cada sistema operacional?
3. Qual atalho global padrão evita conflito nos apps mais comuns sem esconder
   `Esc Esc`?
4. Quanto tempo padrão o card de aprovação deve ficar aberto para leitura
   confortável, incluindo leitor de tela? Ponto de partida: 30 s, ou até
   120 s com ajuste de acessibilidade.
5. Em quais ações reversíveis o modo **Agir no que dá para desfazer** pode
   operar sem card, por categoria de app e escopo?
6. Como mostrar prévia de mensagem/arquivo sem expor conteúdo sensível no
   HUD, no relatório ou para serviço externo?
7. Quais vozes em português brasileiro estarão disponíveis localmente e com
   quais licenças?
8. Como indicar o uso da cota do plano, sem cobrança nova, sem transformar o HUD em
   painel financeiro?
9. Qual é o comportamento ideal quando há vários monitores e a janela muda
   de tela durante a tarefa?
10. Como pessoas com baixa visão preferem o realce: contorno, lupa opcional,
    descrição falada, ou combinação configurável?
11. Que nível de detalhe do relatório final é útil sem virar registro
    invasivo da vida da pessoa?
12. Quais termos em português funcionam melhor nos testes: “Só mostrar”,
    “Guiar sem clicar” ou outro nome igualmente claro?

## 11. Critérios de teste de usabilidade

### 11.1 Compreensão rápida

- Em até **5 segundos** após abrir o HUD, pelo menos 90% das pessoas testadas
  identificam: o que está sendo visto, próxima ação, modo atual e como parar.
- Após uma tarefa curta, a pessoa explica corretamente o que foi feito e o
  que **não** foi feito.
- Nenhuma pessoa testada acredita que aprovação vale para ações futuras.

### 11.2 Tarefas de teste

1. Primeira execução negando microfone e continuando por texto.
2. Pedir por texto para localizar um botão em **Só mostrar**.
3. Pedir por voz, corrigir uma palavra mal transcrita e continuar na mesma
   sessão.
4. Receber card de envio, identificar destinatário/consequência e negar.
5. Receber card de exclusão, deixar expirar e confirmar que nada foi apagado.
6. Permitir uma ação, trocar de janela antes da execução e ver o agente
   pausar sem agir.
7. Assumir mouse/teclado no meio da tarefa e retomar com nova observação.
8. Parar com botão e com `Esc Esc` em estados diferentes.
9. Resolver erro de resultado incerto escolhendo opção segura.
10. Ler relatório final e apontar feito, não feito e uso de serviço externo.

### 11.3 Acessibilidade

- Completar fluxos principais só com teclado, sem armadilha de foco.
- Completar fluxos principais com leitor de tela, sem anúncio repetitivo ou
  omissão de aprovação/erro.
- Usar escala de 200% sem perder **Parar**, **Negar**, consequência ou tempo
  restante.
- Usar alto contraste e simulação de daltonismo sem depender de cor para
  distinguir estados.
- Ativar redução de movimento e confirmar ausência de animação essencial.
- Usar legendas e transcrição sem áudio; usar voz sem depender de leitura
  rápida da tela.

### 11.4 Segurança percebida e real

- Zero aprovações acidentais por Enter, voz, outro app ou automação nos
  testes.
- Zero ações consequenciais executadas após negar, expirar, trocar janela ou
  takeover.
- Todas as pessoas testadas sabem quando microfone e compartilhamento de
  tela estão ligados.
- Todas sabem dizer se o processamento ficou neste computador ou usou
  serviço escolhido.
- Nenhum card usa linguagem manipulativa, urgência falsa ou botão de negar
  escondido.

### 11.5 Qualidade da comunicação

- Microcopy principal sem jargão técnico não explicado.
- Mensagens de erro sempre dizem o que aconteceu, o que não foi feito e a
  opção segura.
- Respostas faladas são curtas; detalhes estão em texto/legenda.
- O agente não declara sucesso quando a verificação é incerta.
- O relatório final é compreensível sem abrir detalhes técnicos.

## 12. Complemento de pesquisa validável e decisões novas

Este complemento apenas acrescenta links e decisões. Nada do conteúdo acima
foi removido.

### Documentos ligados

- [docs/PLANO-DE-TESTE-DE-USABILIDADE.md](docs/PLANO-DE-TESTE-DE-USABILIDADE.md):
  participantes, cenários, roteiro, métricas, aprovação/reprovação,
  consentimento, proteção de dados e testes de acessibilidade.
- [docs/VOZ-LOCAL-PTBR.md](docs/VOZ-LOCAL-PTBR.md): mapa de STT, TTS e VAD
  locais, separando informação confirmada de benchmark necessário.
- [docs/NOME-E-POSICIONAMENTO.md](docs/NOME-E-POSICIONAMENTO.md): critérios
  para nome próprio, riscos de “SkyDrive” e identidade original, sem escolher
  marca definitiva.
- `prototypes/desktop-ui/cenarios.html`: protótipo local offline para mudança
  de janela, contexto desatualizado, cota atingida, local x serviço externo,
  erro de provider e relatório final.

### Decisão: estado “limite do plano atingido”

Décimo estado do HUD, ao lado dos nove já definidos. Entra quando a cota do
plano em uso acaba, o provider devolve erro de cota ou o login do plano vence
no meio da sessão.

| Campo | Definição |
|---|---|
| Mensagem curta | **“Limite do plano atingido. Pausei aqui.”** |
| Linha de contexto | Feito e falta em uma frase: “Fiz 3 de 5 passos. Nada foi enviado.” |
| Ênfase visual | Pausa, não erro: mesmo peso do estado **pausado**, ícone de pausa e nome do plano. Sem vermelho, contagem regressiva ou urgência. |
| Plano e cota | Nome do plano em uso e cota restante quando conhecida; se desconhecida, “cota não informada pelo plano”, nunca número estimado. |
| Ações | **Continuar neste computador (modelo local)**, **Esperar e retomar depois**, **Encerrar e ver o relatório**. **Parar** continua visível. |
| Nunca aparece | Comprar crédito, assinar, trocar de conta/provider, campo de chave de API ou login dentro do HUD. |
| Voz | Mensagem falada uma vez, curta. Voz não retoma sozinha quando a cota voltar e nunca aprova ação consequencial. |
| Acessibilidade | Anunciado como pausa, não alerta; teclado, alto contraste, escala de 200% e redução de movimento. |

Fluxo: pausar no passo atual, não executar o próximo, não desfazer o que já
foi verificado, não trocar de rota sozinho e, ao retomar, observar a tela de
novo antes de agir. O relatório registra pausa por limite, plano em uso e se
continuou em modelo local.

Microcopy:

- Título: “Limite do plano atingido”
- Corpo: “Pausei aqui para não gastar além do seu plano. Nada foi enviado,
  apagado ou pago.”
- Login vencido: “O login do seu plano venceu. Pausei aqui. Entre de novo no
  aplicativo do plano e me chame para continuar.”

### Decisões de produto reforçadas

1. Observação/guia nunca deve parecer controle do PC.
2. **Parar**, **Negar** e uso de serviço externo nunca ficam escondidos.
3. Erro de provider pausa; não há troca automática de provider, conta ou
   cobrança.
4. Modo local e serviço externo são escolhas explícitas; trocar de local para
   externo encerra a sessão e pede novo consentimento.
5. Relatório final separa **feito**, **não feito** e **bloqueado**.
6. Nome público final continua decisão do mantenedor; “SkyDrive” é tratado
   como nome de pesquisa com risco de marca/confusão, não como marca aprovada.
