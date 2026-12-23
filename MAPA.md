# Mapa de referências — 22 dez 2026

Legenda: **Verificado** = repositório localizado e analisado pelo README; **Localizado** = repositório correspondente localizado, pendente de auditoria; **A confirmar** = descrição recebida, mas a fonte exata não foi localizada com segurança. “Reaproveitar” significa ideia/arquitetura, jamais copiar sem auditoria da licença e origem.

| # | Projeto | Plataforma / foco | Situação | Fonte / reaproveitar |
|---:|---|---|---|---|
| 1 | Freefall | referência popular, qualquer modelo | Localizado | `virajverse/freefall`; UX de sessão e provider-agnostic |
| 2 | Opensky | Win/Mac/Linux, instalador assinado | A confirmar | pipeline de releases e assinatura |
| 3 | open-skydive (Anil Matcha) | Mac, vários modelos | **Verificado** | `aninstein/openskydive`; MCP/CLI, VLM, HUD, verificação; GPL-3.0: não incorporar em projeto permissivo |
| 4 | DeskDive | Win/Mac/Linux, Rust, Gemini Live/local | **Verificado** | `lymvista/DeskDive`; daemon, guardrails físicos, HUD excluído, MCP; MIT OR Apache-2.0 |
| 5 | TipTour | Mac, voz, ponteiro, ações | A confirmar | UX de voz + highlight |
| 6 | iCode Dive | Win/Mac/Linux, Claude Code/Codex | **Verificado** | `icodehq/icode-dive`; adapters para agentes de código |
| 7 | localdive | local-only | A confirmar | perfil offline e minimização de dados |
| 8 | Open Skydive (Valen) | multiplataforma, aprova clique | Localizado | `janfengye/open-skydive-valen`; approval gates |
| 9 | airglide | Mac, assistentes paralelos | A confirmar | scheduler e isolamento de tarefas |
| 10 | Freefall (colonelpanic8) | Linux/Win/Android | Localizado | `colonelpanic8/freefall` (há espelhos; validar upstream) |
| 11 | Dive Makeup | multiplataforma, read-only | A confirmar | modo read-only como padrão |
| 12 | OpenSkydive (Steelman Labs) | Mac, concorrência | A confirmar | executor concorrente com lock de foco |
| 13 | OpenDive (zicojiao) | Mac, Gemini Live | A confirmar | adaptador realtime |
| 14 | MiniSkydive | Mac, pesquisa | A confirmar | protótipos/eval |
| 15 | OpenSkydive (nafisfaysal) | Mac, local-first | Localizado | `nafisfaysal/OpenSkydive`; arquitetura local-first |
| 16 | NanoSkydive | Mac/Linux, ~900 linhas | Localizado | `TianyuCodings/NanoSkydive`; referência mínima para PoC |
| 17 | Doppio | Mac, fala/ouve/age | A confirmar | full-duplex de voz |
| 18 | Benson | Mac, voz local | Localizado | `kenveroworks/benson`; STT/TTS local |
| 19 | openSkydive (ThinkFlowLab) | multiplataforma, qualquer modelo | Localizado | `ThinkFlowLab/openSkydive` (validar upstream); abstração de provider |
| 20 | Opendive (BOT-HARI) | Linux, Gemini Live/Whisper | A confirmar | transporte Live + Whisper local |
| 21 | OpenSky (Abhishek) | multiplataforma, Python | A confirmar | prototipagem/evals em Python |
| 22 | Altitude | Mac, assinatura Claude/Codex | A confirmar | bring-your-own-agent |
| 23 | Cloudglide | Mac nativo | Localizado | `zqkra/cloudglide`; polish nativo |
| 24 | OpenSkydive (UllrAI) | Mac, browser testável | A confirmar | playground e testes visuais |
| 25 | open-skydive (Rust) | Mac, rápido/MCP | Localizado | `Rikinshah787/open-skydive`; Rust + MCP |
| 26 | OpenSkydive (Nexting) | Mac, BYO agente | A confirmar | adapter de agentes |
| 27 | SeedDive | Mac, voz mandarim | A confirmar | i18n de fala |
| 28 | SkyBridge | Mac, servidor próprio | A confirmar | servidor local empacotado |
| 29 | ironpet | Mac/iPhone/Watch | A confirmar | aprovação remota somente complementar |
| 30 | Oxidive | Mac, sem tomar ponteiro | A confirmar | execução sem captura do cursor quando possível |
| 31 | RoomKit OSKV | Mac/Linux/Win, revisão de gesto | Localizado | `roomkit-live/roomkit-oskv`; revisão por gesto |
| 32 | Fast urPal | Windows, Gemini Live/comparação | Localizado | `Sh1fuIs/urPal`; voz e comparação de sites |
| 33 | OpenPeeP | Mac, retomável | A confirmar | persistência de sessão/checkpoint |
| 34 | Superdive | Mac, assinatura de agente | A confirmar | adapter de assinatura existente |

## Leitura comparativa confirmada

### O que o Skydive faz (inferência baseada em comparativos públicos nos projetos)

O produto proprietário une áudio/voz, frames da tela e um modelo em tempo real para decidir o próximo gesto no desktop. A experiência central é: falar uma intenção, acompanhar ponteiro/feedback e deixar o sistema operar aplicações com possibilidade de intervenção humana. A equivalência prática vem de captura + interpretação visual + executor de input + política de segurança + interface de sessão — não de um único modelo.

### O que vale adotar

| Capacidade | Referência mais forte | Decisão para o projeto |
|---|---|---|
| Daemon e integração multiplataforma | DeskDive | Rust com backend por SO |
| Segurança e pausa física | DeskDive | obrigatório e local; fail-closed |
| MCP/CLI e verificação | OpenSkydive | contrato pequeno, respostas estruturadas |
| Integração com coding agents | iCode Dive | adapters isolados |
| Modo offline | Benson/localdive | VLM/STT/TTS intercambiáveis |
| Sessões e retomada | OpenPeeP | checkpoint por etapa, sem replay cego |
| Aprovação em dispositivo | ironpet | fase posterior, nunca substitui confirm local para risco alto |

## Regra de licenciamento

Antes de trazer código, cada dependência precisa de: upstream oficial, commit/tag, licença, NOTICE, SBOM e compatibilidade. Código GPL (como o OpenSkydive verificado) só deve ser usado por processo separado/licenciado de modo compatível ou substituído por implementação independente. O caminho seguro do núcleo é MIT/Apache-2.0 e código próprio.
