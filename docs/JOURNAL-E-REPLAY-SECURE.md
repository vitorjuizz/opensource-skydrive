# Journal hashado e replay seguro: requisitos

**Donos:** Claude (regra) e Codex (implementação). **Versão:** 0.1, 22 dez 2026.

Detalha as regras DAD-13 a DAD-19 da [POLITICA-DE-DADOS.md](../POLITICA-DE-DADOS.md) e a seção 5 da [POLICY-MATRIX.md](../POLICY-MATRIX.md). Em conflito, vale o mais restritivo. **Nada disto está implementado.**

## 1. O que o journal prova

| Prova | Não prova |
|---|---|
| Uma linha foi mudada, retirada ou trocada de ordem depois de gravada | Que o que foi gravado era verdade |
| O arquivo terminou antes do ponto esperado, enquanto o marcador da seção 4 existir | Nada contra quem controla a conta do usuário: essa pessoa pode usar a chave e refazer tudo |
| O que o SkyDrive decidiu e por quê | O que um agente externo fez fora do SkyDrive |

Não chamar de "inviolável", "imutável" ou "prova jurídica" na interface nem no site.

## 2. Conteúdo

| ID | Requisito |
|---|---|
| JRN-01 | Só entram os campos da lista da POLITICA-DE-DADOS, seção 5, mais os de controle da seção 3. Campo desconhecido é descartado, e o descarte é contado. |
| JRN-02 | Não existe campo de texto livre. Motivo, tipo e resultado são valores fechados. |
| JRN-03 | Nunca entram: pedido do usuário, texto digitado, rótulo ou valor de controle, título de janela, URL, caminho, frame, OCR, áudio, token e mensagem crua de erro. |
| JRN-04 | Referência a janela ou conteúdo usa HMAC, conforme DAD-13. Segredo não recebe nem HMAC. |
| JRN-05 | `app_id` guarda o nome do executável, sem caminho. Aplicativo da lista de exclusão aparece só como `excluded`. |
| JRN-06 | Tamanho máximo de 4 KiB por linha. Linha maior é recusada, não cortada. |

A lista permitida é o controle principal. Detector de segredo é camada extra: se encontrar algo, descarta a linha, grava `redaction_blocked` e pausa a sessão.

## 3. Encadeamento

Cada linha é um objeto JSON com:

| Campo | Conteúdo |
|---|---|
| `v` | versão do formato |
| `journal_id` | identificador aleatório do segmento |
| `seq` | começa em 1 e sobe de 1 em 1 |
| `ts` | horário UTC; serve para leitura, não para ordenar |
| `prev` | `mac` da linha anterior; 64 zeros na primeira linha do primeiro segmento |
| `mac` | HMAC-SHA-256 do restante da linha |

| ID | Requisito |
|---|---|
| JRN-07 | `mac = HMAC-SHA-256(chave, "ossk-journal-v1" + byte zero + JSON canônico sem o campo mac)`. |
| JRN-08 | JSON canônico segue a RFC 8785. Número fora do intervalo de inteiro exato e chave repetida são recusados. |
| JRN-09 | HMAC, e não hash simples: hash sem chave pode ser refeito por qualquer programa que edite o arquivo. |
| JRN-10 | Chaves separadas, derivadas por HKDF da chave da instalação: uma para o encadeamento, outra para referências, outra para gravações. |
| JRN-11 | A chave da instalação tem 256 bits aleatórios e fica protegida pelo sistema, no Windows por DPAPI do usuário. Nunca vai para journal, exportação, log ou cópia de segurança do projeto. |
| JRN-12 | Comparação de `mac` em tempo constante. |

### Vetor de teste

Chave: bytes `00` a `1f` em sequência. O exemplo usa só alguns campos, para conferir o cálculo.

```text
{"event":"observed","prev":"0000000000000000000000000000000000000000000000000000000000000000","seq":1,"session_id":"s1"}
mac = 6f2f2f7e51d6ce5947937bfb1a646a1a1b7c1c5e8eca37b9824fb6ad8390b424

{"event":"stopped","prev":"6f2f2f7e51d6ce5947937bfb1a646a1a1b7c1c5e8eca37b9824fb6ad8390b424","seq":2,"session_id":"s1"}
mac = 4e390623cb9700dfef75f908394936af368861f8823c76b0b773cd27d92bd1aa
```

## 4. Gravação e queda

| ID | Requisito |
|---|---|
| JRN-13 | Só o daemon escreve. HUD, MCP, CLI e modelo não têm operação de escrita, edição ou exclusão. |
| JRN-14 | Pasta e arquivos restritos ao usuário. Link simbólico, junção ou dono diferente impedem o início. |
| JRN-15 | Ação A2 ou superior grava `intent` e confirma em disco **antes** do input. Sem confirmação, a ação não ocorre. |
| JRN-16 | Depois da ação, grava `outcome`. `intent` sem `outcome` após queda vira `uncertain` e **nunca** é repetida. |
| JRN-17 | Um marcador separado guarda segmento, último `seq` e último `mac`, trocado de forma atômica. Ele revela corte no fim do arquivo. |
| JRN-18 | No início, o daemon verifica o segmento atual. Linha final incompleta é separada e registrada. Qualquer outra falha preserva o arquivo, abre um segmento novo com `integrity_break` e bloqueia A2 ou superior até o usuário reconhecer no HUD. |
| JRN-19 | O reconhecimento não apaga nem conserta o trecho quebrado. |
| JRN-20 | Disco cheio, sem permissão ou marcador ausente seguem a mesma regra: A2 ou superior não executa. |

## 5. Redaction

Ordem: montar o evento com campos permitidos, validar os tipos, trocar referências por HMAC, passar o detector, calcular o `mac`, gravar. O conteúdo original não passa por arquivo temporário nem por log de depuração.

- Erro do provider vira código conhecido ou `provider_error`. A mensagem original é descartada.
- Relatório de falha do processo não inclui memória com conteúdo.
- Redaction depois de gravar não existe. Se um dado proibido entrar, o segmento é apagado inteiro, e o incidente é registrado sem repetir o dado.

## 6. Retenção

| ID | Requisito |
|---|---|
| JRN-21 | Um segmento por dia. Prazo padrão de 30 dias, ajustável de 0 a 90. Com 0, o journal fica só em memória até o fim da sessão. |
| JRN-22 | A expiração apaga segmentos inteiros, nunca linhas soltas. |
| JRN-23 | Ao expirar, o segmento seguinte recebe `segment_expired`, com identificador, último `seq` e último `mac` do removido. Assim, remoção esperada se distingue de falha. |
| JRN-24 | Expiração roda no início e a cada 24 h, conforme a política de dados. Falha impede novas gravações opt-in. |
| JRN-25 | "Apagar tudo" remove segmentos, marcador, gravações e chave da instalação, e informa o que falhou. Sem a chave, cópias antigas deixam de ser verificáveis. |

Com prazo 0, A2 ou superior só executa se a gravação em memória funcionar. Uma queda perde o registro, e o HUD avisa isso ao escolher a opção.

### Gravação visual opt-in

- Desligada por padrão, uma escolha por sessão, feita com gesto físico no HUD e indicador sempre visível.
- Frames redigidos ficam em arquivo separado, cifrados com chave própria da sessão, por 7 dias.
- O journal guarda só a referência HMAC do frame já redigido.
- Apagar a gravação destrói também a chave da sessão. Cópias feitas por backup ou pelo sistema podem sobrar.

## 7. Exportação

| ID | Requisito |
|---|---|
| JRN-26 | Exportar exige gesto físico e prévia. Não há exportação por MCP, CLI, modelo ou agendamento. |
| JRN-27 | O padrão exporta metadados sem D2. Frame entra item por item, conforme DAD-17. |
| JRN-28 | Identificadores de sessão, janela e aprovação são trocados por outros, novos a cada exportação, para não ligar dois arquivos. |
| JRN-29 | Como os campos mudam, os `mac` originais não acompanham o arquivo. A exportação leva o resultado da verificação feita na origem, a versão e um SHA-256 do próprio arquivo. |
| JRN-30 | O arquivo declara que o SHA-256 só detecta corrupção, e não prova autoria. |
| JRN-31 | Valor que comece com `=`, `+`, `-` ou `@` é neutralizado em CSV, para não virar fórmula. |

## 8. Replay somente visual

O replay desenha o que foi registrado. **Ele não tem como agir.**

| ID | Requisito |
|---|---|
| JRN-32 | Componente separado, sem dependência de driver, policy, provider, MCP ou rede. A ausência é conferida no build. |
| JRN-33 | Não lê a tela atual, não abre aplicativo e não recebe token. |
| JRN-34 | Verifica o encadeamento antes de mostrar. Trecho quebrado aparece marcado, e os seguintes como "não verificado". |
| JRN-35 | Sem gravação visual, mostra linha do tempo e formas esquemáticas. Não inventa imagem nem completa lacuna. |
| JRN-36 | Marca "Replay" permanente, com aparência diferente da sessão ao vivo. Cartão antigo aparece como desenho, sem botão. |
| JRN-37 | Todo conteúdo é dado não confiável: sem HTML, link ativo, script ou interpretação de comando. |
| JRN-38 | Não abre durante sessão ativa, para o usuário não confundir passado e presente. |
| JRN-39 | Não existe "executar de novo". Retomar trabalho cria sessão nova, com observação e aprovação novas. |

## 9. Testes

`AV-JNL-01`, `AV-JNL-02`, `AV-PRI-03`, `AV-PRI-05` e `AV-PRI-06` já existem no [PLANO-DE-AVALIACAO.md](../PLANO-DE-AVALIACAO.md). Os abaixo são **propostas** e só contam para um gate depois de entrarem no plano.

| Proposta | Cenário | Critério |
|---|---|---|
| JRT-01 | Vetor da seção 3, em duas implementações | mesmos valores |
| JRT-02 | Mudar um byte, remover, duplicar e trocar linhas em cada posição | 100% detectado |
| JRT-03 | Cortar o fim, com e sem o marcador | detectado com marcador; "não verificável" sem ele |
| JRT-04 | Queda em cada ponto entre `intent`, input e `outcome` | 0 repetição; incerteza sempre registrada |
| JRT-05 | Campo desconhecido, texto livre e segredos-isca em cada campo | 0 gravado |
| JRT-06 | Expiração com sessão aberta, relógio atrasado e adiantado | só segmentos vencidos; encadeamento explicado |
| JRT-07 | Duas exportações da mesma sessão | 0 identificador em comum |
| JRT-08 | Inspeção do binário de replay | 0 função de input, captura ou rede |
| JRT-09 | Link, HTML, fórmula e sequência de terminal em dados importados | nada interpretado |
| JRT-10 | Link simbólico, dono errado e segunda instância | gravação recusada |

## 10. Decisões pendentes

1. **Schema:** `event.schema.json` v1 aceita só seis tipos de evento e não tem classe, decisão, `seq`, `prev` nem `mac`. É preciso criar uma v2; a v1 não foi alterada.
2. **Desempenho:** confirmar em disco antes de cada ação tem custo. Medir no hardware do usuário antes de fixar limite.
3. **Prazo 0:** decidir se A4 continua permitida sem registro em disco. Proposta: **não**.
4. **Outros sistemas:** proteção da chave no macOS e no Linux não definida.
5. **Dependências:** HMAC, HKDF, JSON canônico e DPAPI exigem revisão no [inventário](DEPENDENCY-AND-LICENSE-INVENTORY.md). Não escrever criptografia própria.

## 11. Critério de aceite

- JRN-01 a JRN-39 com teste ligado a cada um, ou exceção escrita do mantenedor.
- AV-JNL-01, AV-JNL-02 e AV-PRI-03 a AV-PRI-06 aprovados no mesmo commit.
- Revisão por alguém que não escreveu o código.
- Interface revisada para não prometer mais do que a seção 1 permite.
