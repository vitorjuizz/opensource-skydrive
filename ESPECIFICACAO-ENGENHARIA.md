# Especificação de engenharia reversa

Este documento transforma o repertório de mercado em **contratos de engenharia**. Ele descreve o sistema a ser construído; não presume acesso a código proprietário e não recomenda copiar implementações cuja licença/origem não tenha sido auditada.

## 1. Modelo de referência: um harness, não apenas um modelo

Os produtos analisados convergem para o mesmo desenho. O modelo interpreta intenção e propõe ações; o harness local decide se pode executá-las, executa, observa de novo e registra o resultado.

```mermaid
flowchart TB
    UI["HUD / chat / voz / CLI"] --> IPC["IPC local autenticado"]
    IPC --> SM["Session Manager"]
    SM --> POLICY["Policy & Risk Gate"]
    SM --> ROUTER["Model Router"]
    SM --> DESKTOP["Desktop Driver"]
    DESKTOP --> OBS["Capture + UIA/AX + OCR"]
    OBS --> ROUTER
    ROUTER --> PLAN["Action proposal"]
    PLAN --> POLICY
    POLICY -->|"allowed"| DESKTOP
    POLICY -->|"needs approval"| HUD["Local approval card"]
    DESKTOP --> VERIFY["Post-action verifier"]
    VERIFY --> SM
    SM --> LEDGER["Local append-only journal"]
```

### Regra estrutural

O modelo nunca chama mouse/teclado diretamente. Ele só devolve `ActionProposal`. O daemon valida, exige aprovação quando necessário, executa e devolve `ActionResult`. Essa separação aparece com variações em DeskDive (controle/safety gate), iCode Dive (tool bridge + policy) e NanoSkydive (ambiente `observe/act`).

## 2. Planos de sistema

| Plano | Conteúdo | Regra |
|---|---|---|
| Dados | frames, árvore de acessibilidade, OCR, áudio, arquivos autorizados | minimizar, redigir, reter localmente por política |
| Controle | estado de sessão, ação proposta, token de aprovação, stop/takeover | não depende do modelo; fail-closed |
| Observabilidade | journal, eventos, hashes, métricas, replay | replay é renderização, não reexecução |
| Integração | MCP, CLI, providers, App Intents/UIA/AX | interfaces versionadas e capability-scoped |

## 3. Contratos principais

### 3.1 Observação

```ts
type Observation = {
  id: string;
  timestamp: string;
  display: { id: string; scale: number; bounds: Rect };
  window?: { id: string; process: string; title: string; bounds: Rect };
  image?: { sha256: string; uri: string; redactions: Rect[] };
  ui_tree?: AccessibleElement[];
  ocr?: OcrToken[];
  capabilities: ("capture" | "uia" | "input" | "hud" | "physical-origin")[];
};
```

- `ui_tree` é a fonte preferencial de alvo: nome, função, estado, retângulo e parent chain.
- Visão/OCR entra como fallback para canvas, apps sem acessibilidade e ambiguidade visual.
- O frame que o modelo viu deve ter `id`; qualquer ação espacial fica vinculada a esse frame.

### 3.2 Proposta e resultado de ação

```ts
type ActionProposal = {
  session_id: string;
  action_id: string;
  basis_observation_id: string;
  kind: "focus" | "click" | "double_click" | "drag" | "type" | "key" | "scroll" | "open_url" | "wait";
  target: ElementTarget | SpatialTarget;
  expected_effect: string;
  risk_hint: "read" | "write" | "irreversible" | "sensitive";
};

type ActionResult = {
  action_id: string;
  status: "executed" | "blocked" | "cancelled" | "stale" | "failed";
  observation_after?: string;
  verification: "confirmed" | "contradicted" | "uncertain";
  reason?: string;
};
```

Antes de input, o driver relê o elemento ou compara a região alvo com o frame-base. Se houver mudança de janela, foco, DPI, conteúdo ou alvo, responde `stale`; não tenta adivinhar.

### 3.3 Token de aprovação local

```text
approval_token = sign(
  session_id, action_id, target_fingerprint, risk_class,
  observation_id, issued_at, expires_at, nonce
)
```

O token é emitido pelo processo local de HUD, é de uso único, expira rápido e não pode vir por MCP, HTTP, modelo ou input sintético. O escopo vincula a aprovação ao alvo e contexto apresentados ao usuário.

## 4. Máquina de estados da sessão

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Observing: iniciar tarefa
    Observing --> Planning: contexto suficiente
    Planning --> Validating: ActionProposal
    Validating --> AwaitingApproval: risco exige aprovação
    AwaitingApproval --> Executing: confirmação física válida
    AwaitingApproval --> Paused: negar ou expirar
    Validating --> Executing: permitido
    Executing --> Verifying: ação terminou
    Verifying --> Observing: mais etapas
    Verifying --> Completed: efeito confirmado
    Observing --> Paused: takeover humano
    Planning --> Paused: stop / erro / ambiguidade
    Executing --> Paused: input físico / stop
    Paused --> Observing: retomar e observar de novo
    Paused --> [*]: encerrar
    Completed --> [*]
```

Retomar **nunca** significa repetir a última ação. Volta a `Observing`, invalida propostas antigas e exige novo grounding.

## 5. Política de segurança determinística

| Classe | Exemplos | Padrão |
|---|---|---|
| Leitura | observar, OCR, apontar, navegar sem login | permitir sob escopo de janela/app |
| Escrita reversível | editar rascunho, preencher sem enviar | modo review ou auto conforme regra explícita |
| Consequencial | enviar, publicar, comprar, instalar, deletar, assinar | aprovação local obrigatória |
| Sensível | senha, MFA, dado financeiro/médico, permissões, chave/API | bloquear/handoff; nunca digitar autonomamente |

> **Decisão de 22 dez 2026:** comprar sai da classe consequencial. Todo pagamento é bloqueado, sem aprovação possível. Consulte [POLICY-MATRIX.md](POLICY-MATRIX.md).

Guardrails adicionais: limite de etapas, tempo, custo, repetição de clique, mudança de foco, taxa de digitação, escopo de janela, domínio permitido e tripwires de comando. A classificação é baseada em `kind + alvo + texto + contexto`, não apenas no que o modelo chama de risco.

## 6. Driver multiplataforma

| Sistema | Captura | Semântica preferida | Input | Risco específico |
|---|---|---|---|---|
| Windows | Windows Graphics Capture/DXGI | UI Automation | SendInput/UIA patterns | DPI, desktop protegido e sessão isolada |
| macOS | ScreenCaptureKit | Accessibility AX | CGEvent/AX actions | TCC: Screen Recording, Accessibility, microfone |
| Linux X11 | XShm/PipeWire | AT-SPI quando existir | XTest/xdotool | foco e origem de input |
| Linux Wayland | Portal/ScreenCast | AT-SPI parcial | compositor/portal específico | input e origem física podem não ser verificáveis |

Cada backend publica `capabilities`. Se não puder provar confirmação local ou origem física, ações consequenciais ficam indisponíveis. DeskDive mostra a decisão correta: suporte parcial declarado é melhor que “compatível” inseguro.

## 7. Estratégia de percepção e grounding

1. Enumerar janela e árvore de acessibilidade.
2. Resolver alvo por `role + normalized name + parent path + bounds`.
3. Revalidar em scan fresco imediatamente antes da ação.
4. Usar visão para alvo sem árvore; pedir coordenada normalizada, nunca pixel cru de tela desconhecida.
5. Checar região do alvo contra observação-base.
6. Após a ação, verificar diffs no ROI, mudança na árvore ou sinal semântico esperado.

Essa sequência é mais robusta que “VLM → pixel → click” e preserva o cursor do usuário quando uma ação semântica/UIA estiver disponível, como demonstra o padrão de Fast urPal.

## 8. Roteador de modelos

| Papel | Responsabilidade | Pode ser local? |
|---|---|---|
| Speech | ASR/VAD/TTS | sim |
| Brain | intenção, plano e tool calls | sim/remoto |
| Grounder | objeto visual → alvo/caixa | sim/remoto |
| Verify | efeito após ação | sim/remoto |
| Safety classifier | complemento da regra determinística | sim/remoto, nunca autoridade final |

Cada provider é um adapter que recebe dados mínimos e declara: `modalities`, `max_frame_bytes`, `streaming`, `function_calling`, `retention`, `region`, `cost`. O core não pode conter protocolo específico de provider.

## 9. Privacidade e armazenamento

- Imagem, áudio e árvore de UI são classificados como dados potencialmente sensíveis.
- Frames locais têm retenção desligada por padrão; audit log guarda hashes/metadados e redige texto secreto.
- Credenciais vivem em keychain/credential store, nunca em JSONL ou prompt.
- Telemetria é opt-in e só recebe medidas agregadas.
- O HUD é excluído da captura por padrão; captura de tela inteira precisa de indicador visível.

## 10. Interfaces externas

### MCP/CLI

MCP oferece apenas `observe`, `guide`, `propose_action`, `status`, `stop` e `history`. Não expõe uma ferramenta irrestrita de mouse/teclado. O daemon medeia cada chamada e o cliente não recebe capacidade de confirmar.

### Integração com agentes de código

O caminho correto é um *handoff* estruturado: contexto de janela, screenshot autorizado, texto de erro, objetivo e limites. O agente de código propõe alteração; o executor desktop continua sob a mesma política. É a contribuição arquitetural mais útil do iCode Dive.

## 11. Avaliação e métricas

| Métrica | Meta inicial |
|---|---|
| Latência de stop/takeover | <100 ms no backend suportado |
| Ação em alvo UIA resolvido | ≥99% em suíte controlada |
| Confirmação indevida por MCP/sintético | 0 casos |
| Ação com observação obsoleta | 0 execuções |
| Pós-verificação inconclusiva | vira pausa, não sucesso |
| Vazamento no modo local | 0 conexões externas verificadas |

Suítes: playground HTML determinístico, apps nativos descartáveis, múltiplos monitores/DPI, troca de foco, prompt injection visível, send/delete/install, live voice com ruído e replay sem injeção de input.

## 12. Ordem de construção

1. Tipos/contratos, journal e policy testável sem UI.
2. Driver Windows ou macOS com observe + `guide` (somente anotar).
3. UIA/AX, revalidação e post-verify.
4. HUD + stop/takeover + confirmação local.
5. CLI/MCP restritos e provider adapter de texto/visão.
6. Voz/realtime e mode isolated onde houver suporte legítimo.
7. Outros sistemas operacionais, persistência de tarefas e conectores.

## Referências técnicas utilizadas

- `lymvista/DeskDive/docs/architecture.md`: daemon single-writer, IPC local, roles de inferência, capability reporting e gates.
- `icodehq/icode-dive/docs/architecture.md`: sidecar, JSON-RPC, ação vinculada a target, validação de frescor, policy e journal.
- `aninstein/openskydive/docs/agent-architecture.md`: loop live, ferramentas, grounding e clicks verificados.
- `TianyuCodings/NanoSkydive/README.md`: interface mínima `observe/act`, streaming e benchmark reproduzível.
