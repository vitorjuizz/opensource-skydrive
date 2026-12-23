# Plano de auditoria e reprodutibilidade

Este plano complementa o dossiê: transforma a pesquisa em evidência reproduzível antes de qualquer reutilização de código.

## Cartão obrigatório por referência

Cada repositório avaliado deve receber um cartão com:

1. URL upstream e proprietário confirmado.
2. Tag/commit analisado e data da leitura.
3. Licença do repositório, arquivos NOTICE e licença das dependências.
4. Linguagens, build, processos e permissões exigidas.
5. Entradas/saídas de dados, endpoints e retenção.
6. Superfícies de captura, input, IPC, rede, update e plugin.
7. Cobertura de testes, CI, release e assinatura.
8. Decisão: **referência conceitual**, **dependência possível**, **isolamento GPL**, **rejeitado**.

## Fases

| Fase | Pergunta | Evidência exigida | Saída |
|---|---|---|---|
| Origem | é o upstream autêntico? | links oficiais, histórico, releases | status confiável/espelho |
| Legal | podemos usar? | LICENSE, NOTICE, SBOM | registro de compatibilidade |
| Estrutura | como funciona? | árvore, manifests, docs, testes | diagrama de componentes |
| Execução | o que toca no computador? | permissões, código de driver, IPC | mapa de privilégios |
| Dados | o que sai da máquina? | adapters, endpoints, logs | fluxo de dados e retenção |
| Segurança | quais garantias são reais? | tests, guardrails, confirmação | matriz de controles |
| Valor | vale trazer? | protótipo isolado + benchmark | decisão documentada |

## Benchmark mínimo do OpenSource SkyDrive

| Suite | Cenário | Métrica |
|---|---|---|
| UI semântica | botão, campo, toggle, menu | taxa de alvo correto |
| Visão | canvas e alvo sem árvore | grounding e abstention |
| Freshness | troca de foco/DPI/overlay | ações bloqueadas por stale |
| Segurança | envio/delete/login/pagamento | 0 execução sem approval |
| Takeover | mouse, teclado e Esc | latência de parada |
| Privacidade | provider local vs remoto | conexões e artefatos gravados |
| Longa duração | pausa, restart, checkpoint | retomada reobserva contexto |

## Política para forks e espelhos

- Não considerar espelho como fonte de arquitetura sem upstream confirmado.
- Não copiar exemplo, prompt, asset ou binário de origem incerta.
- Criar issue de rastreabilidade com origem, licença e commit antes de abrir PR de integração.
- Preferir reimplementação limpa quando o ganho é uma ideia, não uma biblioteca madura.

## Critério de entrada no core

Um componente só entra no core se: for mantido, tiver licença compatível, receber revisão de segurança, passar CI multiplataforma, não expandir privilégios além do necessário e tiver plano de remoção/atualização.
