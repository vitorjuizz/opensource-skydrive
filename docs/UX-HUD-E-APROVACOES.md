# UX do HUD e aprovações — base visual Windows

Documento complementar de experiência visual. Não remove nem resume os
documentos existentes e não altera core Rust, policy ou driver.

Base lida antes desta entrega: `README.md`, `ARQUITETURA.md`,
`ESPECIFICACAO-ENGENHARIA.md`, `MODELO-DE-AMEACA.md`,
`PLANO-DE-AUDITORIA.md`, `TRIAGEM-CODEX-CLAUDE-MUSE.md` e
`docs/FOUNDATION-TECHNICAL.md`. `docs/WINDOWS-DRIVER.md` ainda não existe no
repositório na data desta entrega.

## 1. Verdade do produto nesta etapa

O Marco 0 tem contratos, policy determinística, schemas, CLI e um simulador
offline. Ele **não** tem captura real, UI Automation real, HUD nativo, modelo
externo, rede ou injeção de mouse/teclado.

Portanto, a interface deve dizer com todas as letras:

- “Protótipo visual. Não estou vendo sua tela de verdade.”
- “Nesta etapa, o aplicativo só observa de forma simulada e guia.”
- “Ele não clica, não digita, não envia, não apaga, não instala e não compra.”
- “Pagamento é sempre bloqueado. Senha é sempre digitada por você.”

Nunca usar verbos como “controlando seu PC”, “executando por você” ou
“trabalhando em segundo plano” enquanto a capacidade real for apenas
observação/guia simulado.

## 2. Linguagem visual Windows

- Aparência nativa, simples e profissional: superfícies claras/escuras do
  sistema, bordas discretas, cantos moderados, sombra leve e tipografia do
  Windows (`Segoe UI Variable`, com fallback `Segoe UI`).
- Densidade confortável, alvos de pelo menos 40 px e texto principal legível
  sem depender de zoom.
- Cor de destaque própria, azul-petróleo, usada para foco e guia; âmbar para
  aguardar decisão; vermelho reservado a parar/bloqueio/erro, sempre com
  ícone e texto.
- Sem marca, identidade, ícones ou layout copiados de produto proprietário.
- Janela principal para configurar e revisar; HUD pequeno para acompanhar;
  card modal local apenas para aprovação/bloqueio que exige decisão.
- O HUD não cobre o alvo, não rouba foco e pode ser movido/recolhido, mas o
  botão **Parar** nunca some.

## 3. Arquitetura da informação

```text
Janela principal
├─ Início / status do agente
├─ Escolher janela
├─ Observação
├─ Histórico local
└─ Acessibilidade e limites

Sobre a área de trabalho
├─ HUD de guia (guide mode)
├─ Card de proposta/aprovação
└─ Avisos de bloqueio, expiração, erro e parada
```

Em todas as telas, uma faixa de status responde:

1. **Estado:** offline, observando, guiando, aguardando aprovação, bloqueado,
   parado ou erro.
2. **Vendo:** nenhuma janela, janela simulada escolhida ou, no futuro, janela
   real autorizada.
3. **Não pode fazer:** clicar/digitar/enviar/apagar/instalar/comprar, conforme
   a etapa e a policy.
4. **Parar:** botão visível e `Esc Esc`.

## 4. Fluxos desenhados

### 4.1 Tela inicial / status do agente

Mostra estado **Offline** ou **Parado**, capacidades reais e limites.

- Título: “Agente local em modo de observação”
- Aviso: “Protótipo visual. Nenhuma tela real está sendo capturada.”
- Cartões: “Pode fazer: mostrar passos e registrar eventos locais de
  demonstração”; “Não pode fazer: clicar, digitar, enviar, apagar, instalar,
  comprar ou digitar senha”.
- Ações: **Escolher janela simulada**, **Ver histórico local**, **Parar**.
- Se o limite do plano existente for atingido no futuro: estado próprio
  “Limite do plano atingido”, sem tela de compra, sem pedir API key e sem
  sugerir pagamento. Opções: aguardar, usar modo local quando existir ou
  encerrar.

### 4.2 Seleção de janela

Lista janelas de demonstração com app, título e selo **Simulada**.

- Explicar antes: “Escolher uma janela não autoriza clique nem digitação.”
- Cada item mostra o que seria observado e o que continua proibido.
- Opção de tela inteira não é padrão; quando existir de verdade, exige aviso
  reforçado e indicador permanente.
- Botões: **Observar esta janela**, **Voltar**, **Parar**.
- Janela sensível provável recebe aviso sem afirmar conteúdo: “Pode conter
  informações pessoais. Você pode escolher outra.”

### 4.3 Tela de observação

Mostra a janela escolhida como área simulada, elementos encontrados e resumo
em linguagem simples.

- Faixa: “Observando: Editor — rascunho (simulação)”.
- Lista de elementos: nome, tipo e posição descrita, sem coordenadas cruas.
- Aviso fixo: “Observação não é controle. Nenhum clique será feito.”
- Ações: **Guiar até um elemento**, **Trocar janela**, **Parar**.
- Se a observação ficar velha ou a janela mudar: estado **Bloqueado** ou
  **Erro**, com “A tela mudou. Não fiz nada. Observe de novo.”

### 4.4 HUD discreto de guide mode

HUD compacto no canto, sem cobrir o alvo:

```text
┌──────────────────────────────────────────────┐
│ ◉ Guiando · Editor — rascunho (simulação)    │
│ Passo 1: menu Arquivo. Eu só aponto.         │
│ Não vou clicar.              [Parar]         │
└──────────────────────────────────────────────┘
```

- Realce com contorno e rótulo numerado ao lado do alvo, nunca sobre o texto.
- Ponteiro visual próprio, diferente do cursor da pessoa.
- Botões: **Próximo passo**, **Repetir explicação**, **Parar**.
- Se a pessoa mexer mouse/teclado de forma relevante: **Parado** ou pausado,
  com “Você assumiu. Parei de guiar até você pedir para continuar.”

### 4.5 Card de proposta de ação

Usado para demonstrar como uma proposta futura será apresentada. Nesta etapa,
propostas de clique/digitação/envio/exclusão/instalação são bloqueadas pela
policy do Marco 0; compra é sempre bloqueada.

Campos obrigatórios:

- tipo em destaque: **Enviar**, **Apagar**, **Instalar**, **Alteração
  sensível** ou **Compra bloqueada**;
- ação proposta em verbo concreto;
- alvo: pessoa, arquivo, item, app e janela;
- consequência e possibilidade de desfazer;
- contexto: pedido resumido;
- tempo restante, quando houver aprovação possível;
- **Permitir uma vez** e **Negar**, sem aprovação genérica/permanente;
- frase: “Se negar ou o tempo acabar, nada será feito.”

Compra não mostra botão de permitir. Mostra **Bloqueado**: “Pagamento fica
fora do produto. Não há aprovação possível para comprar.” Senha também não
tem card de permissão: “Você precisa digitar sua senha. Pausei e devolvi o
controle.”

### 4.6 Aprovação, recusa, expiração e bloqueio

- **Aprovação:** só local, física, específica, de uso único e dentro do
  prazo. Depois, revalidar janela/alvo; se mudou, bloquear sem executar.
- **Recusa:** “Você negou. Nada foi feito.” Voltar a estado seguro.
- **Expiração:** “O tempo acabou. Nada foi feito. Peça uma nova revisão se
  ainda quiser.” Sem urgência, sem contagem sonora, sem insistência.
- **Bloqueio:** explicar a regra em linguagem simples: “Bloqueei porque esta
  etapa não permite clique real”, “Pagamento é sempre bloqueado” ou “A tela
  mudou desde a observação”.
- Toda decisão entra no histórico local de demonstração, sem segredo e sem
  conteúdo sensível.

### 4.7 Botão de parada sempre visível

- Botão **Parar** em janela principal, HUD, card e histórico.
- `Esc Esc` para a sessão; depois de parar, nova sessão é necessária,
  refletindo a regra atual do simulador.
- Ao parar: “Parado. Não estou observando nem guiando. Nada novo será feito.”
- Parar não apaga histórico automaticamente nem esconde o que já aconteceu.

### 4.8 Histórico/auditoria local

Lista cronológica local com horário, estado, janela simulada, proposta,
decisão e resultado.

- Filtros: tudo, aprovações, recusas, expirações, bloqueios, erros, paradas.
- Cada item diz também o que **não** aconteceu: “não enviou”, “não apagou”,
  “não clicou”.
- Sem screenshot, senha, código, chave ou texto sensível por padrão.
- Ações futuras de exportar/apagar histórico exigem confirmação própria e
  explicação de retenção; não fazem parte deste protótipo.

## 5. Estados explícitos

| Estado | Mensagem principal | Ênfase visual | Ações |
|---|---|---|---|
| **Offline** | “Offline. Nada está sendo observado.” | Cinza, ícone de desconectado | Escolher janela simulada, histórico |
| **Observando** | “Observando a janela escolhida. Não vou agir.” | Azul-petróleo, olho | Guiar, trocar janela, parar |
| **Guiando** | “Guiando passo a passo. Eu só aponto.” | Azul-petróleo, marcador numerado | Próximo passo, repetir, parar |
| **Aguardando aprovação** | “Preciso da sua decisão para esta ação específica.” | Âmbar, mão/pausa, borda reforçada | Permitir uma vez, negar, parar |
| **Bloqueado** | “Bloqueei esta ação. Nada foi feito.” | Vermelho contido, escudo/alerta | Entender motivo, voltar, parar |
| **Parado** | “Parado. Não estou observando nem guiando.” | Cinza escuro, quadrado de parada | Nova sessão simulada, histórico |
| **Erro** | “Algo não pôde ser confirmado. Pausei sem agir.” | Vermelho/âmbar, alerta | Observar de novo, encerrar, histórico |

Estados complementares previstos: **limite do plano atingido**, **permissão
ausente** e **tela mudou**. Eles devem ser tratados como pausa/bloqueio
seguro, nunca como convite a pagar, inserir chave ou conceder permissão ampla.

## 6. Sistema de avisos

Todo aviso responde, nesta ordem:

1. **O que está acontecendo:** “Estou observando Editor — rascunho
   (simulação).”
2. **O que não pode fazer:** “Não clico, não digito e não envio.”
3. **O que aconteceu com a ação:** permitida uma vez, negada, expirada ou
   bloqueada, sempre com “nada foi feito” quando aplicável.
4. **Como interromper:** “Toque em Parar ou pressione Esc duas vezes.”

Avisos não usam culpa, urgência falsa, dupla negação, botão escondido ou
benefício inventado. **Negar** tem peso visual equivalente a **Permitir uma
vez**. O botão de permitir nomeia a ação: “Permitir enviar uma vez”, nunca
“OK” ou “Continuar”.

## 7. Acessibilidade

### Teclado

- Todos os controles alcançáveis por Tab, com foco visível forte.
- Ordem lógica: status → conteúdo → ação segura → negar → permitir uma vez →
  parar, validada em teste.
- `Esc Esc` para; atalhos adicionais configuráveis e sem conflito silencioso.
- Enter acidental não aprova ação sensível; foco inicial nunca fica em
  **Permitir**.

### Leitores de tela

- Nomes completos: “Parar sessão”, “Negar envio”, “Permitir enviar uma vez”,
  “Estado: guiando, só apontando”.
- Mudanças de estado anunciadas uma vez; aprovação, bloqueio e erro com
  prioridade, sem repetição.
- Alvo descrito por nome e função, não por coordenadas.
- Histórico navegável por títulos/listas e equivalente textual de todo ícone.

### Contraste, escala e movimento

- Meta WCAG 2.2 AA; alto contraste do Windows respeitado.
- Nenhum estado depende só de cor: ícone, texto, borda ou padrão acompanham.
- Texto e interface funcionam com escala de pelo menos 200% sem esconder
  **Parar**, **Negar**, consequência ou tempo restante.
- Redução de movimento respeitada; sem pulso rápido, perseguição de cursor ou
  animação essencial.
- Alvos de toque/clique confortáveis e espaçamento suficiente para erro
  motor.

## 8. Protótipo navegável local

Arquivo: `prototypes/desktop-ui/index.html`.

- Abre direto no navegador, sem conta, API key, internet, servidor local,
  build ou dependências.
- Dados são fictícios e ficam só na página; recarregar reinicia a demonstração.
- Demonstra: início/status, seleção de janela simulada, observação, HUD de
  guia, proposta, aprovação demonstrativa, recusa, expiração, bloqueio de
  compra/clique, parada e histórico local da sessão da página.
- A aprovação do protótipo é apenas visual: ela **não** executa ação no PC,
  não chama driver, não acessa janela real e não grava arquivo.

## 9. O que está conectado e o que não está

| Parte | Situação |
|---|---|
| Documento de UX/HUD | Especificação visual e de comunicação |
| Protótipo HTML | Visual navegável local, dados fictícios |
| Core Rust/policy | Não alterado por esta entrega |
| Driver Windows real | Ainda não existe nesta entrega; `docs/WINDOWS-DRIVER.md` ausente |
| Captura/UIA reais | Não conectadas ao protótipo |
| Clique/digitação reais | Não existem no protótipo e seguem bloqueados no Marco 0 |
| Aprovação real | Não conectada; card é demonstração visual |
| Histórico | Apenas lista em memória da página do protótipo |

## 10. Critérios de aceite visual

- Em menos de 5 segundos, a pessoa diz o estado, o que está sendo visto, o
  que o app não pode fazer e como parar.
- Ninguém entende observação/guia como controle do PC.
- **Parar** aparece em todas as telas e estados.
- Compra aparece sempre bloqueada, sem botão de permitir.
- Senha devolve o controle à pessoa, sem campo para digitar no agente.
- Recusa e expiração deixam claro que nada foi feito.
- Fluxos principais funcionam com teclado, leitor de tela, alto contraste,
  escala alta e redução de movimento.
