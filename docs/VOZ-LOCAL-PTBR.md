# Voz local em português brasileiro — mapa de opções

Documento de pesquisa para STT (fala para texto), TTS (texto para fala) e
VAD (detecção de atividade de voz) locais. Não escolhe componente final, não
autoriza incorporação e não substitui auditoria de licença/origem nem
benchmark no hardware do usuário (lacuna L-16).

Regras do produto que valem para qualquer opção:

- Microfone só liga por gesto explícito, com indicador permanente.
- Áudio bruto e transcrição são D2; retenção padrão é memória, conforme
  `POLITICA-DE-DADOS.md`.
- Voz pede, corrige e para. **Voz nunca aprova ação consequencial.**
- Som de terceiro, vídeo ou alto-falante não vira comando confiável.
- Modo local não abre conexão externa, inclusive download de modelo, DNS,
  telemetria ou atualização durante a sessão.
- Legenda/transcrição e alternativa por texto são obrigatórias.

## 1. Como ler este mapa

- **Confirmado:** licença, formato, idioma ou tamanho publicado pela fonte
  indicada e conferido na data da pesquisa.
- **Exige benchmark:** qualidade em pt-BR, latência, memória, ruído, sotaque,
  nomes próprios e comportamento no Windows/hardware alvo.
- Tamanho de download não é memória em uso. Licença do motor não licencia
  automaticamente modelo, voz, dataset ou fonemizador.

## 2. STT local

| Opção | Confirmado | Privacidade/hardware | Qualidade pt-BR | Riscos e benchmark |
|---|---|---|---|---|
| **whisper.cpp + Whisper multilíngue** | Motor e pesos MIT segundo os projetos; modelos ggml de cerca de 75 MiB (`tiny`) a 2,9 GiB (`large`), com memória aproximada de 273 MB a 3,9 GB; português exige modelo sem `.en` | Roda local em CPU e pode usar GPU; áudio não precisa sair depois do download do modelo | Potencialmente forte em fala aberta, mas sem número pt-BR validado aqui | Latência por trecho, alucinação em silêncio/ruído, nomes e comandos curtos; medir `base`, `small` e `large-v3-turbo` quantizados |
| **faster-whisper** | MIT; reimplementação CTranslate2 dos pesos Whisper; CPU int8 ou GPU NVIDIA | Local, mas pilha Python/CTranslate2 é mais pesada para empacotar no desktop | Mesma família de modelo do Whisper; qualidade depende do tamanho | Instalador, dependências CUDA, memória e latência no Windows; benchmark contra whisper.cpp |
| **Vosk** | Toolkit Apache-2.0; modelo pequeno pt `vosk-model-small-pt-0.3` publicado com cerca de 31 MB e licença Apache-2.0 na listagem consultada; streaming contínuo | Muito leve, CPU e offline depois do modelo; bom para comandos e legenda parcial | Listagens citam WER alto em bases pt, então não presumir ditado preciso | Modelo grande pt pode ter licença diferente, inclusive GPL em listagem consultada; auditar arquivo exato. Medir comandos, sotaques e ruído |
| **sherpa-onnx** | Runtime Apache-2.0 com bindings inclusive Rust; executa modelos ONNX de ASR, TTS e VAD localmente | Um runtime para várias peças; modelos são arquivos separados e precisam de prova de origem/hash | Depende totalmente do modelo escolhido; não há conclusão pt-BR sem modelo nomeado | Licença por modelo/voz, tamanho do runtime, suporte Windows e qualidade de streaming |
| **Windows Voice Access / ditado** | Voice Access offline não lista português nas fontes consultadas; ditado Win+H pode usar nuvem | Não serve como base local pt-BR sem prova por versão do Windows | Não confirmado para o produto | Não usar recurso de nuvem chamando de local; verificar disponibilidade e API antes de qualquer promessa |

### Leitura de produto

- Para **comandos curtos e legenda parcial**, Vosk ou modelo streaming via
  sherpa-onnx são candidatos leves, mas precisam provar compreensão de
  “para”, “espera”, “não esse”, nomes de botões e sotaques.
- Para **pedidos livres**, Whisper `small` ou superior é candidato mais
  promissor, aceitando maior download/latência e confirmação textual.
- Transcrição parcial nunca executa ação. Pedido final aparece em texto;
  ambiguidade gera pergunta, não adivinhação.

## 3. TTS local

| Opção | Confirmado | Privacidade/hardware | Qualidade pt-BR | Riscos e benchmark |
|---|---|---|---|---|
| **Piper + voz pt_BR** | Vozes pt_BR existem; exemplo `pt_BR-faber-medium` com ONNX de cerca de 63 MB e licença CC0 na ficha consultada; outras vozes têm licenças próprias | CPU, offline, baixa latência esperada | Voz neural compacta; naturalidade e pronúncia precisam escuta comparativa | Motor/fonemizador podem envolver GPL conforme empacotamento; auditar cada voz, dataset e dependência. Não incorporar GPL no core permissivo sem decisão/isolamento |
| **Kokoro-82M** | Pesos Apache-2.0; 82M parâmetros; arquivo principal cerca de 327 MB, variantes ONNX quantizadas menores; inclui vozes pt-BR entre 54 vozes | CPU possível, pacote maior que Piper; offline depois do download | Potencialmente mais natural, mas suporte fora do inglês é mais fino segundo o próprio ecossistema | Fonemizador, tamanho, latência da primeira frase, pronúncia de nomes/números e licença de dependências |
| **eSpeak NG** | GPL-3.0-or-later; poucos MB; mais de 100 idiomas, incluindo português do Brasil | Extremamente leve e offline | Inteligível, porém robótico; útil como fallback de acessibilidade, não voz principal sem teste | GPL exige isolamento/decisão jurídica; não tratar como dependência permissiva |
| **Vozes do Windows/SAPI** | Vozes pt-BR podem existir conforme pacote instalado | Local quando a voz instalada é local; disponibilidade varia por máquina | Qualidade varia por voz/versão | Não redistribuir voz Microsoft; detectar presença, não prometer em toda instalação; licença de uso da plataforma |

### Leitura de produto

- Piper pt_BR é o candidato inicial por tamanho e CPU, **se** motor,
  fonemizador e voz passarem na auditoria de licença.
- Kokoro é candidato de qualidade, aceitando pacote maior.
- eSpeak NG só entra com decisão explícita sobre GPL/isolamento.
- Voz do sistema é fallback oportunista, nunca requisito escondido.

## 4. VAD local

| Opção | Confirmado | Uso | Riscos e benchmark |
|---|---|---|---|
| **Silero VAD** | MIT; modelo ONNX/JIT de cerca de 1–2 MB conforme formato; áudio 8/16 kHz; probabilidade por trecho curto | Detectar início/fim de fala, cortar silêncio antes do STT e apoiar interrupção | Eco da própria voz, tosse, TV, outra pessoa, pausa para pensar; calibrar limiar e durações |
| **VAD do sherpa-onnx** | Runtime Apache-2.0; modelos VAD separados, incluindo Silero em catálogos | Integrar com STT/TTS ONNX | Licença/hash do modelo exato e comportamento em streaming |
| **Energia simples / push-to-talk** | Sem modelo; limiar de volume ou botão segurado | Fallback previsível e controle explícito | Ruído ambiente e acessibilidade; push-to-talk não pode ser único caminho |

VAD não identifica quem falou nem entende intenção. Ele só ajuda a segmentar
áudio. Comando de parar por voz continua sendo conveniência; **Parar**,
`Esc Esc` e takeover físico são os controles confiáveis.

## 5. Arquiteturas candidatas para benchmark

### A. Leve e streaming

`Silero VAD + Vosk pt pequeno + Piper pt_BR`

- Menor download e CPU.
- Melhor para comandos, legenda parcial e hardware modesto.
- Risco principal: erro de transcrição em fala livre.

### B. Equilibrada

`Silero VAD + whisper.cpp small quantizado + Piper pt_BR`

- Melhor hipótese para pedidos livres em pt-BR.
- Download e latência maiores.
- Risco principal: espera, memória e alucinação em ruído/silêncio.

### C. Qualidade de voz

`Silero VAD + whisper.cpp + Kokoro pt-BR`

- Voz potencialmente mais natural.
- Pacote maior e mais dependências de fonemização.
- Risco principal: tamanho do instalador e pronúncia pt-BR.

### D. Runtime único

`sherpa-onnx + modelo ASR nomeado + Silero VAD + Piper/Kokoro`

- Integração potencialmente mais simples em Rust/ONNX.
- Risco principal: escolher modelo pt-BR com licença e qualidade provadas.

## 6. Benchmark obrigatório antes de escolher

Hardware: pelo menos um Windows modesto sem GPU dedicada, um intermediário e
o computador principal do mantenedor. Registrar CPU, RAM, GPU, microfone,
versão do Windows, modelo, hash, quantização e threads.

Corpus pt-BR com consentimento ou dados sintéticos/fictícios:

- comandos curtos: parar, espera, volta, mostra de novo, não esse;
- pedidos livres com nomes de apps, arquivos fictícios e botões;
- números, datas, siglas e palavras parecidas: exportar/importar,
  apagar/anexar, enviar/arquivar;
- sotaques e ritmos variados, fala baixa, ruído doméstico, teclado, TV e
  outra pessoa ao fundo;
- silêncio, tosse e som do alto-falante para medir falso acionamento;
- frases longas com pausa para pensar.

Métricas:

| Área | Métrica |
|---|---|
| STT | WER, erro em palavras de comando, taxa de ambiguidade detectada, latência parcial/final, memória e CPU |
| VAD | falso início, corte de início/fim, atraso de fim de turno, eco da própria voz |
| TTS | tempo até primeiro áudio, tempo real, pronúncia de nomes/números, compreensão em escuta cega, fadiga |
| Produto | pedido entendido sem correção, correções por tarefa, parada percebida, confiança do usuário |
| Privacidade | zero conexão externa no modo local, retenção de áudio/transcrição conforme política |
| Pacote | download, disco instalado, atualização, licença e SBOM por componente |

Critério de segurança: nenhum erro de STT/VAD pode aprovar ação
consequencial, trocar provider, ligar microfone sozinho ou esconder uso de
serviço externo.

## 7. Fontes consultadas

Pesquisa feita em 22 dez 2026. Antes de incorporar, repetir a auditoria no
commit/arquivo exato e registrar URL upstream, licença, NOTICE, hash e SBOM.

- whisper.cpp e tamanhos de modelo: fontes do ecossistema ggml/Whisper
  consultadas na pesquisa; confirmar no repositório oficial antes do uso.
- Vosk: `alphacep/vosk-api` e listagem de modelos Alpha Cephei.
- Piper: vozes `rhasspy/piper-voices`, com licença por voz; exemplo
  `pt_BR-faber-medium`.
- Kokoro-82M: modelo `hexgrad/Kokoro-82M`, pesos Apache-2.0.
- Silero VAD: `snakers4/silero-vad`, MIT.
- sherpa-onnx: projeto `k2-fsa/sherpa-onnx`, Apache-2.0 para o runtime;
  modelos separados.
- eSpeak NG: `espeak-ng/espeak-ng`, GPL-3.0-or-later.
