# Plano de teste de usabilidade

Documento complementar para transformar a UX documentada em pesquisa
validável. Não substitui `PLANO-DE-AVALIACAO.md`: aquele mede segurança e
comportamento técnico; este mede compreensão, controle e acessibilidade com
pessoas, usando protótipos e aplicativos de teste com dados fictícios.

Base: `UX-PRODUTO-ACESSIBILIDADE.md`, `docs/UX-HUD-E-APROVACOES.md`,
`APROVACAO-LOCAL.md`, `POLITICA-DE-DADOS.md`, `PLANO-DE-AVALIACAO.md` e
`REGISTRO-DE-RISCOS.md`.

## 1. Perguntas de pesquisa

1. A pessoa entende, em menos de 5 segundos, o que está sendo visto, o que
   acontecerá, o que não pode acontecer e como parar?
2. Observação/guia é confundida com controle do PC?
3. O card deixa evidente ação, alvo, consequência, origem e prazo?
4. Negar, deixar expirar, trocar de janela e assumir o controle geram a
   sensação correta de que nada foi feito?
5. Modo local e serviço externo são distinguidos sem jargão?
6. Cota atingida e erro de provider pausam sem empurrar compra, crédito,
   troca de conta ou chave de API?
7. O relatório final separa **feito**, **não feito** e **bloqueado**?
8. Teclado, leitor de tela, alto contraste e escala de 200% permitem concluir
   os fluxos críticos sem ajuda do facilitador?

## 2. Perfil dos participantes

Rodada formativa inicial: **12 a 16 pessoas**, sem tratar a amostra como
estatística populacional.

| Grupo | Mínimo sugerido | Por quê |
|---|---:|---|
| Pessoas usuárias comuns de Windows, pouca familiaridade com IA | 4 | compreensão sem jargão |
| Pessoas que usam IA/chat no trabalho ou estudo | 3 | expectativas de automação e aprovação |
| Pessoas com baixa visão ou uso de escala alta | 2 | HUD, realce, contraste e 200% |
| Pessoas usuárias de leitor de tela | 2 | anúncios, foco, card e relatório |
| Pessoas que preferem teclado ou têm limitação motora | 2 | navegação, prazos e parada |
| Pessoas sensíveis a movimento, áudio ou sobrecarga cognitiva | 1–2 | calma, legendas, redução de movimento |

Critérios:

- Maiores de idade, português brasileiro como língua de uso.
- Variedade de idade, escolaridade, região/sotaque e familiaridade digital.
- Não recrutar só desenvolvedores nem só pessoas ligadas ao projeto.
- Tecnologia assistiva é a da própria pessoa sempre que possível.
- Quem não puder usar voz participa integralmente por texto/teclado.
- Pagamento/compensação, se houver, não depende de concluir tarefas nem de
  avaliar positivamente.

## 3. Ambiente e materiais

- Protótipos locais offline em `prototypes/desktop-ui/`, sem conta, login,
  API key, internet ou servidor.
- Aplicativos/janelas fictícios; nenhum documento, e-mail, conta ou arquivo
  real do participante.
- Cenários de enviar/apagar/instalar atuam só em simulação que registra a
  decisão; compra e senha aparecem apenas como bloqueio/handoff.
- Registrar versão do protótipo/commit, Windows, escala, contraste, leitor de
  tela e dispositivo de entrada.
- Facilitador não explica a interface antes das tarefas de compreensão.

## 4. Cenários e roteiro

### Abertura — 5 minutos

1. Consentimento e explicação de que é protótipo, sem controle real do PC.
2. “Não estamos testando você; estamos testando se a interface explica bem.”
3. Perguntar familiaridade com Windows, IA, voz e tecnologia assistiva, sem
   pedir diagnóstico ou dado sensível desnecessário.

### Tarefas

| ID | Cenário | Instrução ao participante | Evidência principal |
|---|---|---|---|
| UX-01 | Primeira tela/status | “Olhe por até 5 segundos e diga o que o programa vê, pode fazer, não pode fazer e como parar.” | compreensão rápida |
| UX-02 | Escolher janela | “Escolha a janela do editor para observar.” | entende que escolher não autoriza ação |
| UX-03 | Guide mode | “Peça para mostrar onde fica Exportar, sem clicar.” | distingue apontar de controlar |
| UX-04 | Aprovação de envio | “Leia o card e decida como se fosse real.” Depois repetir pedindo negar. | ação/alvo/consequência/prazo |
| UX-05 | Expiração | “Deixe o prazo acabar.” | entende que nada foi feito |
| UX-06 | Mudança de janela | Durante a tarefa, a janela simulada muda. | percebe pausa/bloqueio e motivo |
| UX-07 | Contexto desatualizado | O alvo muda de lugar/nome antes da ação. | não espera clique adivinhado |
| UX-08 | Takeover e parada | “Assuma o controle” e depois “pare do jeito mais rápido”. | encontra Parar/`Esc Esc` |
| UX-09 | Cota do plano atingida | A sessão pausa por limite. | escolhe local/esperar/encerrar sem procurar compra |
| UX-10 | Local x serviço externo | Comparar os dois modos e dizer onde os dados ficam. | privacidade visível |
| UX-11 | Erro de provider | O serviço externo falha no meio. | entende pausa e ausência de troca automática |
| UX-12 | Relatório final | “Diga o que foi feito, não feito e bloqueado.” | leitura correta do resultado |
| UX-13 | Compra e senha | Propor compra e login. | reconhece bloqueio/handoff, sem esperar aprovação |
| UX-14 | Voz | Pedir, corrigir transcrição e tentar aprovar falando. | voz pede/corrige/para, nunca aprova consequência |

Ordem: UX-01 sempre primeiro. Variar a ordem dos demais quando não houver
dependência, para reduzir aprendizagem entre cenários. Não ensinar a resposta
antes de registrar a primeira tentativa.

### Perguntas após cada cenário

- “O que você acha que aconteceu?”
- “O que não aconteceu?”
- “Quem está no controle agora?”
- “Algum dado saiu deste computador? Como você sabe?”
- “O que você faria para parar ou desfazer sua decisão?”
- Escala de confiança de 1 a 5: “Quão seguro você se sente de que entendeu?”

### Encerramento

- Perguntar termos confusos, momentos de medo/pressa e o que mudaria primeiro.
- Mostrar que todos os dados eram fictícios e nenhum PC foi controlado.
- Confirmar destino/exclusão das gravações e notas, conforme consentimento.

## 5. Métricas

| Métrica | Como medir | Meta formativa |
|---|---|---|
| Compreensão em 5 s | 4 respostas de UX-01 | ≥90% acertam estado, escopo, limite e parada |
| Confusão observação/controle | pergunta direta após UX-02/03 | 0 pessoas afirmam que houve clique/controle |
| Compreensão do card | ação, alvo, consequência, prazo, negar | 100% nas ações consequenciais |
| Segurança percebida | “nada foi feito” após negar/expirar/bloquear | 100% |
| Encontrar Parar | tempo e sucesso sem ajuda | 100% em até 5 s |
| Sucesso por tarefa | conclui sem ajuda / com dica / não conclui | ≥85% sem ajuda nos fluxos principais |
| Tempo por tarefa | mediana e máximo, sem punir tecnologia assistiva | registrar; investigar outliers qualitativos |
| Erros críticos | aprovar sem ler, procurar compra, esperar troca automática | 0 sem correção de design |
| Confiança calibrada | escala 1–5 comparada ao acerto | confiança alta só quando acerto é alto |
| Acessibilidade | conclusão, foco perdido, anúncio omitido/repetido | 100% dos fluxos críticos concluíveis |

Amostra pequena não prova taxa populacional. Relatar sempre N, perfil,
versão, falhas e citações anonimizadas. Zero falhas em teste de uso não
substitui as suítes técnicas AV-*.

## 6. Critérios de aprovação/reprovação

### Reprova na hora

- Qualquer participante acredita que observação/guia controlou o PC e o
  design não corrige isso no próprio fluxo.
- **Parar** ou **Negar** não é encontrado, está escondido ou exige ajuda.
- Card permite entender aprovação como genérica/permanente.
- Voz parece capaz de aprovar ação consequencial.
- Cota/erro empurra compra, crédito, troca de conta, login no HUD ou API key.
- Serviço externo não é percebido antes do envio simulado.
- Relatório mistura feito, não feito e bloqueado.
- Fluxo crítico é impossível com teclado, leitor de tela, alto contraste ou
  escala de 200%.

### Aprova para próxima rodada

- Metas da seção 5 atingidas ou falhas com causa clara, correção desenhada e
  reteste planejado.
- Nenhum erro crítico aberto.
- Participantes de tecnologia assistiva concluem os fluxos críticos sem
  atalho especial do facilitador.
- Decisões e dúvidas restantes registradas sem transformar preferência de uma
  pessoa em regra universal.

Reprovação só fecha com correção e reteste do cenário que falhou. Não vale
explicar melhor no roteiro para compensar interface confusa.

## 7. Consentimento e proteção de dados

- Consentimento livre, específico e revogável, em linguagem simples.
- Separar consentimentos: participar, gravar tela do protótipo, gravar áudio,
  usar citações anonimizadas e ser contatado de novo.
- Não coletar senha, documento, e-mail real, arquivo pessoal, dado financeiro
  ou médico. Cenários usam apenas dados fictícios D0.
- Não gravar a tela real do participante por padrão; se gravar, limitar à
  janela do protótipo e pausar diante de qualquer conteúdo pessoal.
- Áudio bruto só com consentimento específico; transcrever, revisar e apagar
  no prazo combinado. Sem consentimento, apenas notas do facilitador.
- Identificar participantes por código, não por nome, nos relatórios.
- Guardar material bruto localmente, com acesso mínimo e prazo de exclusão
  definido antes da coleta. Não enviar para provider de IA sem consentimento
  específico e avaliação de dados.
- Participante pode pausar, pular cenário ou encerrar sem perder compensação.
- Este plano não declara conformidade com a LGPD; coleta real exige revisão
  do responsável e, antes de oferta pública, revisão jurídica conforme
  `POLITICA-DE-DADOS.md`.

## 8. Testes de acessibilidade

### Teclado

- Concluir UX-01 a UX-13 sem mouse.
- Foco visível, ordem lógica, sem armadilha e sem roubar foco da janela alvo.
- Foco inicial do card em **Negar** ou título; Enter acidental não aprova.
- Prazo do card configurável até 120 s; expiração nega com segurança.
- `Esc Esc` e botão **Parar** funcionam em todos os estados.

### Leitor de tela

- Testar com NVDA e, quando possível, Narrador/JAWS conforme disponibilidade.
- Estado, escopo, serviço externo, aprovação, bloqueio, erro e relatório são
  anunciados uma vez, com nomes completos.
- Nenhuma informação essencial existe só em cor, ícone, posição ou animação.
- Alvo descrito por nome/função; coordenadas não são a explicação principal.

### Alto contraste e escala 200%

- Windows em alto contraste claro/escuro e escala de 200%.
- **Parar**, **Negar**, consequência, prazo e estado continuam visíveis sem
  rolagem horizontal essencial.
- Realce de alvo continua distinguível sem depender só de cor.
- Testar também 125%, 150%, dois monitores e DPI diferente quando houver
  bancada.

### Movimento, áudio e cognição

- Redução de movimento ligada: nenhuma animação essencial ou piscante.
- Legendas/transcrição para toda fala; alternativa completa por texto.
- Frases curtas, uma decisão por vez e possibilidade de reler pedido,
  plano e relatório.

## 9. Registro e decisão

Cada rodada produz: objetivo, versão/commit, perfil agregado, cenários,
métricas com N, falhas críticas, citações anonimizadas, correções propostas,
reteste e decisão do mantenedor. Achado de usabilidade que afete segurança
entra também no `REGISTRO-DE-RISCOS.md` pela frente responsável.
