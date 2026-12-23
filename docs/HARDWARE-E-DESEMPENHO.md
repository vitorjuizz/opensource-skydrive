# Hardware e desempenho — hipóteses mensuráveis

Este documento não publica requisito mínimo nem números estimados. O projeto ainda não tem driver Windows, captura real, voz ou modelo local; qualquer número antes de benchmark seria especulação.

## Hipóteses a testar

| Área | Hipótese | Como medir | Não concluir antes do teste |
|---|---|---|---|
| UIA | leitura semântica consome menos que captura contínua | CPU, RAM, latência p50/p95/máxima por árvore | compatibilidade entre aplicativos |
| WGC | captura de uma janela é mais previsível que tela inteira | GPU, RAM, frames descartados, atraso | suporte em conteúdo protegido/HDR |
| HUD | overlay discreto não degrada interação perceptível | CPU/GPU em idle e durante update | que não rouba foco |
| OCR local | custo cresce com resolução e frequência | CPU/GPU, RAM, latência e taxa de erro | precisão em texto pequeno |
| Voz local | STT/TTS/VAD varia por modelo e hardware | RAM/VRAM, CPU/GPU, tempo até transcrição/fala | qualidade pt-BR |
| Modelo local | planejamento visual pode exceder computador comum | memória, VRAM, tokens/s e latência | viabilidade como padrão |
| Stop | caminho de parada precisa permanecer curto sob carga | p50/p95/máxima e falhas | origem física comprovada |

## Protocolo de bancada

Registrar por execução:

- commit, versão do Windows, CPU, RAM, GPU, driver gráfico, monitor, escala DPI e energia;
- app alvo, tamanho da janela, monitor ativo, modo HDR e sessão local/RDP;
- N, semente e fixtures;
- p50, p95, máximo, uso máximo e médio de CPU/RAM/GPU;
- falhas, timeouts, quedas de precisão e motivo de exclusão.

Comparar sempre a mesma tarefa em três rotas: UIA-first, OCR/visão simulada e abstention. Uma rota mais rápida que erre ou aceite contexto obsoleto reprova.

## Critérios antes de publicar hardware mínimo

1. Repetir a suíte em pelo menos três classes de máquina.
2. Publicar intervalo observado, não promessa universal.
3. Separar modo guide-only de captura, voz e modelo local.
4. Declarar consumo em idle e em pico.
5. Repetir depois de mudança de driver, modelo, Windows SDK ou pipeline gráfico.
