# Assistente OSSK (experimental)

Programa para Windows que ouve em português, lê os controles de uma janela e clica, digita, rola e abre programas, enquanto a pessoa usa outra janela. Comandos conhecidos e rotinas rodam sem IA. Para o resto, quem decide os passos é o Codex (ChatGPT) ou o Claude Code já instalado no computador, com o login do plano da pessoa.

**Exceção autorizada pelo mantenedor em 22 dez 2026, para uso no próprio computador.** Ele age antes de os gates G1 a G3 terminarem. Fica fora do workspace principal: o núcleo, a policy e o driver continuam só com leitura e guia. Não é versão pública nem prova de segurança.

## Barreiras

O modelo só propõe. O código em `src/guard.rs` decide:

| Situação | Resultado |
|---|---|
| pagamento, compra, banco reconhecido, senha, código, cartão, documento | nunca (com "Permitir tudo", ver abaixo) |
| enviar, publicar, apagar, instalar, confirmar, botão sem nome, terminal | cartão de permissão |
| Modo cuidadoso, ligado de fábrica | cartão antes de cada passo |
| usar o mouse, o teclado ou o foco da pessoa | cartão, uma vez por pedido |
| enviar os textos de uma janela ao modelo | cartão, por programa |
| "Permitir sempre" registrado para aquele passo | faz sem perguntar |
| cartão respondido por outro programa ou depois de 30 s | não |
| Tab com o cartão na tela, sem estar digitando | permite uma vez; não vale para pagamento |

- Esc duas vezes para tudo. Quando um passo usa o mouse ou o teclado e a pessoa mexe neles, o passo é interrompido; o assistente espera ela parar por 1,5 s, lê a tela de novo e continua. Depois de 45 s de espera, encerra o pedido.
- A cada passo o alvo é lido de novo e precisa ter o mesmo papel, o mesmo nome e estar visível.
- Texto da tela vai ao modelo como dado. Mesmo que o modelo obedeça a uma página maliciosa, as barreiras acima continuam.
- Claude Code só é aceito com login do plano, sem ferramentas e sem MCP; o Codex, com login do ChatGPT, em conversa isolada, sem ferramentas, sem MCP e sem as instruções da pessoa. Chave de API e outro provedor são recusados.

## Trabalhar por trás

Clique, texto e rolagem usam a acessibilidade do Windows (UI Automation: `Invoke`, `Select`, `Toggle`, `Value`, `Scroll`), que age no controle sem mouse, teclado nem foco. O ponteiro laranja mostra o alvo, só quando ele está à vista. Se o controle não aceitar esse caminho, o assistente pede permissão antes de usar a entrada física. Uma ação que foi tentada e falhou não é repetida à mão, para não acontecer duas vezes.

| Estado da janela | O que funciona |
|---|---|
| visível, na mesma ou em outra tela | clicar, escrever, rolar, ler por linha, mover |
| encoberta | clicar, escrever, mover; a rolagem só aparece quando a janela volta a ser vista |
| minimizada | abre atrás da janela em uso, sem foco, e age |
| programa ou perfil fechado | só "abra" abre; "mostre" avisa que está fechado. Se a pessoa digitou há menos de 4 s, abre atrás |

- A busca (`src/desk.rs`, `src/places.rs`) é local e sob demanda: monitores, janelas, programa, título e perfil do Chrome. O perfil vem dos dados que o Chrome publica na barra de tarefas e da lista `Local State`. Nomes são comparados pelo som, então "João Victor" acha "João Vitor".
- Dois destinos possíveis geram uma pergunta curta.
- O Chrome congela uma janela que nunca foi vista. Nesse caso ela é minimizada e reaberta por trás para acordar.
- Do Chrome, a busca enxerga perfis, janelas e a aba ativa de cada janela. Abas em segundo plano não são lidas.
- Sessão isolada do Windows foi avaliada e descartada: pede edição Pro e outro login, e um perfil do Chrome não abre em duas sessões ao mesmo tempo.
- O modelo não recebe imagem da tela. Só recebe nomes de controles, depois do cartão, e a lista dos programas abertos, sem títulos.

## Sem IA

`src/local.rs` entende abrir programa ou perfil, mostrar, mover entre telas, minimizar, dizer onde está, clicar, escrever em um campo, abrir site, pesquisar, rolar, ler, esperar, pausar, continuar e parar. Rolar, mover, minimizar e controlar a leitura começam na pausa da fala, antes de a frase terminar.

**Rotinas** (`src/routines.rs`): nome, apelidos e até 30 passos, cada um sendo um desses comandos. Ensina-se falando ("ensinar a rotina bom dia") ou escrevendo na aba Rotinas. O alvo é procurado na hora da execução, e cada passo passa pelas mesmas permissões. Ficam em `rotinas.dat`, cifradas para a conta da pessoa.

**Leitura** (`src/reader.rs`): roda em uma thread própria. Rolagem de 12 a 300 px por segundo no maior contêiner que rola, ou uma seta que acompanha a linha. Se a página, a aba ou a janela mudou, avisa em vez de continuar em outro lugar. Sem linhas confiáveis, fica só a rolagem.

`medidas.csv` guarda, sem o texto do pedido, o tempo até a primeira ação e o número de chamadas ao modelo.

## Microfone sempre ligado

Há quatro jeitos de ouvir.

**Voz grátis** (`src/cloud.rs`, padrão com chave do Groq ou do Gemini): na primeira pausa de 0,3 s, o som daquela frase vai para o Whisper do Groq; quando o limite de um modelo acaba, passa para o outro modelo do Groq, depois para o Gemini e por fim para o modelo deste computador, que só é aberto nesse caso. A conexão fica aberta entre as frases (WinHTTP). Um comando completo é entregue com 0,4 s de silêncio e uma frase terminada com 0,6 s, em vez de 0,8 s. Não gasta o limite do ChatGPT nem do Claude. O plano grátis do Groq aceita 100 áudios por dia em cada modelo (conferido em 24/12/2026).

**Voz nova deste computador** (oferecida ao abrir, 416 MB): Parakeet TDT 0.6B v3, da NVIDIA (CC-BY-4.0), convertido pelo ggml-org, no mesmo `ouvido.exe`. Entende português e inglês, sem cota. `instalador/preferir.py` muda a busca de palavras do motor: nunca escreve outros alfabetos, prefere os nomes da pessoa e lê a frase curta também como um dos comandos de `src/comandos.txt`. O que ela não reconhecer como comando vai, só aquela frase, para o Groq ou o Gemini, se estiverem ligados. Medido em 24/12/2026 com duas vozes sintéticas e 80 comandos: 0,37 s por frase com 3 núcleos, 48 iguais letra por letra e 18% das palavras diferentes, contando trocas sem efeito como "fecha" e "feche"; o modelo local antigo teve 33% e 14 s. Em frases comuns, 5%.

**Correção do que foi ouvido** (`src/hearing.rs`): "fecha essa arma" vira "fecha essa aba", só onde a troca forma um comando. O botão Entender inglês liga os mesmos comandos em inglês.

**Voz pelo ChatGPT** (só para quem ligar, porque gasta o mesmo limite do Codex): o som vai para a OpenAI por uma chamada WebRTC que o próprio Codex abre (`codex app-server`, `thread/realtime/start`, interface experimental), com o login do plano. As palavras voltam enquanto a pessoa fala. A chamada fecha depois de 2,5 minutos sem fala e reabre na próxima. O Codex exige uma conversa por trás dela: fica sem ferramentas, em sandbox de leitura, e qualquer turno que a voz iniciar sozinha é interrompido. Se a chamada falhar, o programa avisa e passa para a voz local.

**Voz neste computador**: dois modelos, um leve para o texto ao vivo e um melhor para a frase final, ficam carregados em `ouvido.exe`, processo local sem rede. O texto aparece na barra enquanto a pessoa fala, e a frase vai para o modelo do plano depois de 0,8 s de silêncio. Falar durante uma tarefa muda o pedido em andamento.

- Botão laranja quer dizer microfone aberto. Desligado, o dispositivo é fechado e o sinal do Windows some.
- O som não é gravado. O texto entendido vai para o provedor, inclusive conversa por perto e som de vídeo. A primeira ligação explica isso e pede confirmação.
- Frase que não é pedido para o computador deve ser ignorada. Quem decide é o modelo, então pode errar; as barreiras acima continuam.
- Por voz dá para negar um cartão e parar. Permitir, nunca.

## Quanto vai para a IA

Cada pergunta leva as instruções básicas (6,8 mil letras; eram 15,7 mil), só as instruções do assunto do pedido, e no máximo 90 controles da janela, começando pelos que têm a ver com o pedido. Se um passo falha, a pergunta seguinte leva tudo.

Um pedido de um passo só ("clique naquilo", "vai em Repasses") tenta primeiro sem IA: `local::nearest` acha o controle que tem as palavras ditas, mesmo com uma letra trocada, e nunca adivinha um botão que apaga, envia ou paga. Se não achar, vai uma pergunta curta (`plan::BRIEF`, cerca de 3,4 mil letras com até 40 controles); se ela não resolver, vai a completa. Entre as IAs grátis, a que não escrever nada em 4 s perde a vez. Cada pergunta abre uma conversa nova no ChatGPT, preparada enquanto as ações rodam, para não pagar de novo pelas telas anteriores; no Claude, a cada três. Em uma página com 400 controles, o teste `a_question_carries_only_what_the_request_needs` mede 7,5 mil letras no lugar de 28,9 mil.

## Copiar e colar

"Copie o link da página" lê o endereço da aba, sem teclado. "Cole o link" mostra um cartão com o conteúdo e o lugar, e só depois escreve. Colar não envia. O conteúdo copiado nunca vai para a IA: ela sabe apenas se é um link ou um texto. Chave de sistema, número de cartão e o que um gerenciador de senhas marcou como secreto não são colados. CPF e código pedem um cartão próprio. Ctrl+V pede cartão, a não ser com "Permitir tudo".

## Ver a tela

O programa manda ao plano a lista de botões e campos da janela. Quando a lista não basta (um ícone, uma seta, um passo que falhou ou um pedido com cor ou posição), manda também uma imagem só daquela janela, com um cartão próprio por programa. A imagem é apagada depois da resposta. Funciona com o ChatGPT; com o Claude, por enquanto, vai só a lista. A imagem mostra tudo que está à vista na janela, sem esconder números. Janelas de banco e de senhas nunca são lidas.

O modelo rápido começa o pedido. O que pensa mais entra sozinho quando há imagem ou quando um passo falha.

## Organizar uma pasta

"Organize a pasta" move os arquivos soltos da pasta aberta no Explorador para subpastas dela, com um cartão que mostra a lista. Não apaga, não substitui e não sai da pasta. Não há "desfazer" automático: a resposta e a memória dizem o que foi movido.

## Memória

O programa guarda os últimos 40 pedidos, o que foi feito em cada um e em que janela, por até 12 horas. Os 8 mais recentes vão com cada pedido que precisa da IA, para que "ela", "essa conversa" e "de novo" tenham sentido. O arquivo `memoria.dat` fica cifrado pelo Windows para a conta da pessoa. Pedidos que citam senha, código ou cartão não são guardados. "Esqueça a conversa" apaga tudo.

## A ilha

Uma pílula fina no topo da tela, no meio. O texto e o microfone ficam dentro dela, e a pessoa escreve ali mesmo. Com o mouse em cima aparecem o X e os três pontos. O X para o que estiver em andamento, desliga o microfone e tira a ilha da tela; o programa continua aberto para o atalho Ctrl+Alt+V ou o ícone trazerem de volta. Fechar de vez fica em Ajustes.

Com o microfone ligado ou durante uma tarefa, a ilha encolhe: um ícone que se mexe com a voz e, embaixo, o que ele ouve ou o título da tarefa, com um botão que para. Passar o mouse traz a pílula de volta.

## O que ele mostra na tela

- A resposta aparece letra por letra. Uma pergunta no meio da tarefa aparece ao lado do que está em jogo.
- **Anotações**: marcas ao lado de controles e uma lista de passos que ele risca quando termina. Os cliques passam por elas. "Limpe a tela" apaga; somem sozinhas depois de 10 minutos.
- "Mostre como funciona" abre uma demonstração curta.

## Combinar o envio

O assistente guarda por 10 minutos a mensagem que escreveu e não enviou. "Envie" manda essa mensagem, sem IA, só se o campo ainda tiver texto. Depois de "toda vez que eu estalar os dedos, envie", um estalo faz o mesmo (`voice::Snaps`): som curto, agudo e isolado, sem tecla ou clique por perto. Palmas e outros sons parecidos também contam.

Nome de janela que a voz trocou ("cloud", "fox it") é achado pelo som entre as janelas abertas (`places::find_near`). Se nada parece, ele pergunta com números e lembra a resposta até fechar.

Em página, uma quebra de linha é escrita com Shift+Enter: Enter sozinho enviaria cada linha como uma mensagem.

"Apague as últimas 3 mensagens" e "apague o que você mandou sobre as notas" (`chats.rs`) abrem a seleção do WhatsApp, marcam todas em sequência, apagam e confirmam, sem IA. O que o assistente escreveu em conversas fica só na memória, até fechar. Antes de apagar, o número de selecionadas precisa ser o do pedido; "para todos" vem antes de "para mim", que também pode ser pedido.

## Planilhas

`tabela` cola linhas e colunas de uma vez no Excel ou no Google Planilhas e devolve o que estava copiado. Fórmulas que chamam outro programa, um site ou outra planilha são recusadas.

### Arquivo CSV ou Excel

`sheet.rs` lê o arquivo direto do disco, sem rolar a tela. `buscar_planilha` devolve só as linhas com todos os termos. `organizar_planilha` grava uma cópia `.xlsx` ao lado do original, com colunas escolhidas, filtro, ordem e cores, e a abre. O original nunca é alterado e nenhuma fórmula é gravada. Lê a primeira aba.

## Regras da pessoa

"Toda vez que…", "sempre que…", "quando eu falar…" e "crie essa regra…" guardam a frase em `minhas-instrucoes.txt`, que vai com cada pedido à IA e aparece em Ajustes. "Quais são as regras?" lista e "esqueça a regra dos pop-ups" apaga. A IA só guarda uma regra quando a fala da pessoa pediu: texto de página não ensina. Com uma regra de fechar pop-ups, o programa procura o botão de fechar por até 6 s depois de abrir um site, sem IA.

## Frase cortada

Se a fala para em "no", "da", "sobre" ou em um verbo sozinho ("copie"), o programa espera a outra metade: 2,6 s, ou 1,3 s para o verbo sozinho. "Para" logo depois de "desça" não é ordem de parar.

## Caixas, listas e clique sem efeito

- `marcar` e `desmarcar` leem o estado da caixa antes: a que já está certa não é tocada.
- `repetir` clica em todos os controles com o mesmo nome até acabar, com uma só chamada à IA. Para se a lista não diminuir. Cada clique passa pelas mesmas regras.
- Se o último clique não mudou nada na janela, a IA é avisada e tenta de novo antes de dizer que fez.
- Item de lista de página (conversa do WhatsApp) que ignora a acessibilidade recebe o clique por mensagem à página.

## Versão 1.0

| Módulo | O que faz |
|---|---|
| `learn.rs` | Pedido que deu certo pela IA e só usou passos sem cartão roda sem IA na vez seguinte. Só é guardado depois que a pessoa continua sem reclamar; "não", "errado" ou "você não…" apaga. Passo que envia, escreve, paga ou exclui nunca é aprendido. |
| `extras.rs` | Vocabulário por som, palavra de ativação, apelidos, dados para formulários e horários. Tudo em `meus.dat`, fechado pelo Windows. |
| `sheet.rs` | Várias abas, `agrupar`, `somar`, gráfico e planilha nova a partir de uma tabela. |
| `pages.rs` | Junta, divide e separa páginas de PDF, sempre em arquivo novo. |
| `audio.rs` | Áudio do WhatsApp (ogg/opus) ou wav, transcrito pelo modelo de voz deste computador. |
| `diary.rs` | Histórico de 7 dias com hora e imagem da janela. Sem imagem de banco, governo ou senhas. |
| `phone.rs` | Pedidos pelo Telegram, com um bot da própria pessoa. Só o celular pareado por código é ouvido; não abre porta. |

- **Dados da pessoa:** a IA recebe só o nome do dado e escreve `{{telefone}}`; o valor é posto aqui, e some também do texto dos campos que volta para ela. Senha, código e cartão não entram.
- **Conversa certa:** se o campo da mensagem diz de quem é a conversa e o pedido fala de outra, nada é escrito.
- **Mensagem:** `mensagem` passa o mouse sobre a mensagem, espera os botões e reage, responde, encaminha ou apaga.
- **Desfazer:** arquivos movidos ou renomeados, aba fechada, janela mexida e texto trocado, até 20 passos.
- **Atualização:** procura em Downloads um instalador mais novo e só abre depois do clique da pessoa.
- **Horários:** valem só com o assistente aberto.

Ficaram de fora: reconhecer só a voz do dono (sem um modelo próprio, erraria demais), editar o Excel aberto (sem Excel na bancada para testar) e assinatura digital.

## Extensão do Chrome

A pasta `extensao/` liga cada perfil do Chrome ao programa. Com ela, a página é lida e movida direto, sem a acessibilidade do Windows, o mouse ou o teclado. No Chromium de teste: leitura de 48 controles em 7 ms, clique em 29 ms e escrita em 32 ms, contando ida e volta.

- **Como ligar:** diga "instale a extensão". Em `chrome://extensions`, ligue o Modo do desenvolvedor, clique em "Carregar sem compactação" e cole o endereço copiado. Uma vez em cada perfil. O Chrome não deixa um programa fazer isso sozinho.
- **O que melhora:** cliques, campos, listas suspensas, caixas desenhadas pela página, quadros internos, shadow DOM, X sem nome em pop-up, abas, voltar, recarregar e texto inteiro.
- **Sem ela:** em página interna, PDF, outro perfil ou se ela demorar, vale o caminho anterior.
- **Caminho dos dados:** o Chrome abre este mesmo programa como ponte (native messaging) e a ponte fala com o assistente por um pipe do Windows. Cada lado confere que o outro é o mesmo executável. Nenhuma porta de rede é aberta e a extensão não acessa a internet.
- **O que não sai da página:** valor de senha, código e cartão. Quadros de "não sou um robô" não são lidos nem tocados.
- **Permissões:** as mesmas regras e cartões; pagamento segue com o seu clique.
- **Testes:** `testes/extensao.py` (Chromium no Linux) e `tests/extensao.rs` (Chrome for Testing no Windows).

## Permitir tudo

Um botão nos Ajustes desliga todos os cartões, por decisão do dono. Ligar exige um clique ou tecla de verdade; desligar funciona também por voz ("pare de permitir tudo"). A barra mostra "tudo liberado" enquanto estiver ligado. Nesse modo (`judge_free`), por decisão do dono em 24 dez 2026:

| Situação | Resultado |
|---|---|
| qualquer tecla ou atalho, qualquer site https, login, enviar, apagar | faz |
| pagar, comprar, transferir; em janela de banco, também Enter e botão que confirma ou não diz o que faz | cartão com clique físico, todas as vezes; voz e registro não valem |
| senha, código do cartão, número de cartão, gerenciador de senhas | nunca; a pessoa digita, ou o Chrome preenche a que estiver salva |
| textos de página de banco ou do governo | só ChatGPT ou Claude, nunca uma IA grátis |

O reconhecimento de pagamento e de banco é por palavras: um botão com nome enganoso pode escapar.

Com um cartão na tela, a voz aceita "permitir" e "permitir sempre", só como frase inteira. Quem estiver perto do microfone, ou um vídeo, também pode dizer isso.

## Mais de uma IA

ChatGPT, Claude e Gemini, uma conta de cada. A escolhida responde primeiro; se falhar ou o limite acabar, a próxima responde, por dez minutos. "Grátis" nos Ajustes guarda chaves do Gemini, do Groq e do OpenRouter, cifradas pelo Windows, e só chama modelos sem preço. Chaves pagas (xAI, OpenAI, Anthropic, Cerebras) são recusadas. O site do ChatGPT não é automatizado: os termos da OpenAI proíbem extrair respostas por programa e contornar limites. No plano grátis, o Google usa o conteúdo para melhorar produtos, com revisão humana, e pede para não enviar dado pessoal ou confidencial. Não há rodízio de várias contas do mesmo serviço: os termos do Google e da xAI proíbem contornar limites.

## Sem IA

Rodam no PC, sem chamada nenhuma: abrir, fechar, minimizar, maximizar, restaurar, trazer para a frente, mover de tela e pôr janelas lado a lado; abrir, trocar e fechar abas; abrir pasta pelo nome, criar pasta, mover arquivos (por nome ou tipo) e "desfaça"; volume e música. Mover nunca substitui um arquivo. "Desfaça" vale para a última mudança, até o programa fechar.

### Versão 1.2: mais pedidos sem IA (`src/easy.rs`)

- `parse` só aceita o pedido inteiro. Sobrou uma palavra que ele não conhece, o pedido vai para a IA como antes. `plain` tira o que só enfeita ("me abre o UOL aí pra mim") e tenta de novo.
- Pesquisa dentro de sites conhecidos, contas, data e hora, páginas de configuração do Windows (lista fechada em `PANELS`), cookies, primeiro resultado de uma lista, organizar Downloads e procurar contato no WhatsApp.
- "OK", "Aceitar" e semelhantes só valem como botão de cookies quando algo na página fala de cookies.
- Rotinas e regras prontas entram uma única vez (`prontas=1` em `preferencias.txt`). O que a pessoa já tinha não muda e o que ela apagar não volta.
- "Trabalhe sem IA" (`sem_ia=1`) impede qualquer chamada ao modelo para pedidos. A voz pelo ChatGPT é outro ajuste.
- A espera por pop-ups depois de abrir um site (até 6 s) termina quando chega outro pedido, também o escrito.

### Versão 1.3: painel novo, contas e nome

- `src/app/panel.rs`: janela sem moldura do Windows, coluna de páginas e caixas desenhadas por `draw.rs`. Botões e campos continuam controles nativos, com teclado e leitor de tela. A conversa é desenhada a partir do mesmo texto que o relatório usa.
- `src/connect.rs`: diz se cada programa oficial está instalado e com login, instala pelo endereço oficial da empresa depois de um "sim" e abre o login no navegador. A senha nunca passa pelo assistente.
- `src/grok.rs`: Grok pelo Grok Build, com a conta da pessoa. Pasta própria (`grok/`), sem ferramentas, sem configurações de outros programas; o pedido e as sessões são apagados depois de cada resposta. Login com chave de API é recusado.
- `src/free.rs`: Groq, Mistral e OpenRouter. A chave é testada no serviço antes de ser guardada e pode ser trocada ou excluída. Chaves da xAI, OpenAI, Anthropic e Cerebras são recusadas.
- `src/usage.rs`: pedidos do dia, tempo médio e o limite que o próprio serviço informa. Sem o texto dos pedidos. Se o Claude avisar que passou a usar cobrança além do plano, o assistente para.
- `brain::Relay`: as grátis se revezam a cada pedido; a que bateu no limite descansa (70 s nas grátis, 10 min nos planos). "Mais rápida" ordena pelo tempo medido.
- O nome escolhido aparece no painel e serve para chamar. `extras::Kept::called` aceita o nome nas três primeiras palavras ou no fim, e grafias com o mesmo som ("Max", "Macs").

## Permitir sempre

O cartão oferece "Permitir sempre" e diz até onde a autorização vai. Ela vale para o mesmo tipo de ação, no mesmo controle e no mesmo programa. Em navegadores vale para o mesmo site, reconhecido pelo fim do título. Em botões genéricos como "OK", botões sem nome e no Enter, vale só para o mesmo título de janela.

- Só um clique físico registra. Nem o modelo, nem a voz, nem outro programa registram.
- Todo cartão tem essa opção, por decisão do dono do programa: também excluir, instalar, terminais, botões sem nome e colar texto. Depois de registrado, o passo não pergunta mais, mesmo quando não dá para desfazer.
- Pagamento, senha e janelas de banco reconhecidas continuam recusados, mesmo com registro.
- A lista fica em `%LOCALAPPDATA%\OSSK Assistente\permissoes.dat`, cifrada pelo Windows para a conta da pessoa, com data e número de usos. Arquivo danificado vale como lista vazia.
- O painel mostra e remove cada autorização.

Limites: um site pode copiar o título de outro. E um registro de apagar, enviar ou escrever em terminal vale também quando o modelo entende o pedido errado ou é enganado por um texto da tela; só "para" e Esc duas vezes interrompem.

## Velocidade

- **Enquanto a pessoa fala** (`local::Speech`): em "abra o UOL e pesquise notícias", a primeira parte começa quando a segunda aparece. O que envia, apaga ou fecha espera o fim da frase.
- **Enquanto a IA escreve** (`plan::ready`, `Task::perform`): cada ação roda assim que chega inteira, sem esperar o fim da resposta. As barreiras são as mesmas.
- O modelo leve usa o menor esforço de raciocínio que o Codex oferece; o que pensa mais entra quando um passo falha ou há imagem.

Não é um modelo de vídeo e voz contínuos como o do Skydive: esse modelo não está disponível fora do aplicativo da OpenAI.

## Teclado e mouse próprios

O Windows tem um só cursor e um só foco. O assistente tem um ponteiro desenhado e age por acessibilidade. Em campos de conversa do Chrome, as letras vão como mensagens à página (`src/mail.rs`), e o programa confere se o texto chegou. Atalhos com Ctrl, Alt ou Win e clique duplo usam por um instante o teclado e o mouse de verdade; no fim, a janela e o cursor da pessoa voltam ao lugar.

## Documentos, print e área de trabalho

- `ler`: texto inteiro de um PDF ou arquivo de texto (Downloads, Documentos, área de trabalho, pasta aberta) ou da janela. PDF escaneado vai como imagem. Linhas com cartão ou chave são escondidas.
- `print`: a tela da janela em uso vai para Imagens e para a área de transferência.
- Ícones da área de trabalho abrem pelo nome.

## Limites conhecidos

- As listas de palavras não cobrem tudo. Banco em navegador só é reconhecido pelo título da janela.
- Programas como administrador, jogos e telas sem acessibilidade não funcionam.
- O instalador não tem assinatura digital.
- Distribuir a rota com Claude a outras pessoas depende da L-15 e da L-25.

## Montar e testar

`instalador/montar.sh <pasta>` monta o instalador no Linux. O workflow `assistente experimental` instala em um Windows real, usa um substituto do modelo, confere clique, digitação, navegador, recusas, cartões e parada, roda os cenários de `tests/cenarios.rs` (uma pessoa digitando sem parar enquanto o assistente age em dois perfis do Chrome), testa o Codex verdadeiro com um ChatGPT falso, transcreve áudio em português e desinstala.

Ainda sem teste automático: microfone físico, pausa pelo mouse em Windows real (só em simulador), conta real do Claude e do ChatGPT, WhatsApp de verdade, vários monitores e escalas de tela.
