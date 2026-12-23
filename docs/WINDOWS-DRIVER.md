# Driver Windows: somente leitura e guide

O crate `windows-driver` lista janelas reais, lê os controles de uma delas pela Microsoft UI Automation e diz onde um controle está. **Ele não clica, digita, rola, muda foco, usa clipboard, abre rede nem desenha na tela.**

## Observação, guide e automação

| | Observação | Guide | Automação |
|---|---|---|---|
| O que faz | Lê metadados e controles da janela escolhida | Relê a janela e devolve descrição e posição de um controle | Clicaria ou digitaria |
| Muda o aplicativo? | Não de propósito; veja a nota sobre navegadores | Igual à observação | Sim |
| Situação | **Entregue** | **Entregue**, sem desenho na tela | **Não existe neste crate** |

O guide só responde se janela, título, identificador, tipo, nome e posição do alvo continuarem iguais. Se algo mudou, devolve `ElementNotFound`, e é preciso observar de novo.

## Capabilities

| Capability | Declarada? |
|---|---|
| `WindowEnumeration` | Sim |
| `WindowObservation` e `AccessibilityTree` | Sim, se a UI Automation abrir ao criar o driver |
| `GuideOverlay` | Não: o driver informa a posição, mas não desenha |
| `PhysicalTakeoverSignal` | Não |
| `InputInjection` e `NetworkListener` | Não |

Em outros sistemas, `WindowsDriver::new()` devolve `UnsupportedPlatform`, e nenhum driver é criado.

## Permissões

- Windows 10 versão 1703 ou superior, em sessão com área de trabalho aberta.
- Usuário comum. Não peça nem use execução como administrador.
- O Windows **não mostra pedido de permissão** para ler a UI Automation. O consentimento precisa vir do HUD, que ainda não existe.

A versão mínima vem do modo de DPI usado. O teste real rodou só no Windows do CI do GitHub.

## Executar

No Windows, com o Rust 1.85.1 do projeto, na raiz do projeto, confirme primeiro o driver compilado:

```powershell
cargo run --locked -p ossk-cli -- windows
cargo run -p windows-driver --example inspect -- doctor
cargo run -p windows-driver --example inspect -- list
cargo run -p windows-driver --example inspect -- details JANELA
cargo run -p windows-driver --example inspect -- observe JANELA
cargo run -p windows-driver --example inspect -- guide JANELA ALVO
```

Pela sessão com policy, que é o caminho recomendado:

```powershell
cargo run --locked -p ossk-cli -- windows list
cargo run --locked -p ossk-cli -- windows observe JANELA
cargo run --locked -p ossk-cli -- windows guide JANELA ALVO
```

Antes de ler, o CLI mostra a janela e espera a palavra `sim`. Ele recusa rodar sem terminal interativo, para dificultar que outro programa capture os textos. Isso reduz o risco, mas não detém um programa que simule um terminal. Gerenciadores de senha e autenticadores conhecidos não são listados nem lidos; **site de banco no navegador não é detectado**.

`JANELA` é o identificador mostrado por `list`, e `ALVO` é o mostrado por `observe`. O exemplo imprime textos da janela no terminal porque você pediu. Não cole essa saída em issues.

Exemplo de resposta do guide:

```text
Button "Salvar", em x=128, y=231, 100x30 px. Nenhuma ação foi feita.
```

Em código:

```rust
let driver = WindowsDriver::new()?;
let window = &driver.list_windows()?[0];
let observation = driver.observe(&window.id)?;
let answer = driver.guide(&observation, &observation.elements[0].id)?;
```

## Privacidade

- O crate não grava nem registra em log. Títulos e nomes vão só para quem chamou.
- Ele pede cinco propriedades: tipo, nome, posição, se é senha e se está fora da tela. **O valor dos campos nunca é pedido.**
- Campo de senha aparece como `[campo protegido]`, sem nome e sem filhos. Se não for possível saber se é senha, vale a mesma regra.
- O nome do processo vem sem o caminho, que pode conter o nome do usuário.
- **Nome de controle pode ser conteúdo.** Em textos, mensagens e páginas, a UI Automation usa o próprio texto como nome. Trate toda observação como D2. Segredo exibido como texto comum não é detectado.
- `Observation` tem `Debug`. Não o use em logs.

## Erros

| Erro | Quando |
|---|---|
| `UnsupportedPlatform` | Fora do Windows |
| `Stopped` | Depois de `stop`; é definitivo para aquele driver |
| `WindowNotFound` | Janela fechada, minimizada ou identificador antigo |
| `ElementNotFound` | Alvo inexistente ou alterado desde a observação |
| `CapabilityUnavailable` | Com o motivo abaixo |

Motivos: `accessibility_tree`, `accessibility_window`, `accessibility_busy`, `accessibility_timeout`, `accessibility_traversal_failed`, `window_not_responding`, `window_changed_during_scan`, `window_enumeration` e `read_thread`. `accessibility_traversal_failed` significa que a UI Automation falhou no meio da árvore; o resultado inteiro é recusado, para que uma árvore parcial nunca pareça completa.

## Limitações reais

- **Árvore incompleta:** a leitura para em 3.000 nós, 40 níveis ou cerca de 3 s. `observe_with_report` informa em `truncated`; `observe` não informa.
- **`stop` não interrompe uma leitura em curso.** Ele vale para as chamadas seguintes. A espera por uma leitura termina em até 6 s, e uma leitura presa impede novas até acabar.
- **Navegadores e apps Electron** podem ligar o próprio modo de acessibilidade ao serem lidos. Isso não muda conteúdo, mas pode deixá-los mais lentos.
- **Janela de administrador** pode aparecer vazia ou incompleta. UAC, tela de bloqueio e desktop protegido não são lidos.
- **Alvo coberto:** o driver não verifica se outra janela está por cima.
- **Jogos, canvas e apps sem UI Automation** podem não mostrar controles. Não há captura de imagem nem OCR.
- **Título que muda sozinho** durante a leitura causa recusa.
- **Janelas** minimizadas, sem título, de outra área de trabalho virtual ou do próprio processo não são listadas.
- Identificadores valem só enquanto a janela e o controle existirem. Não os guarde.

## Como a leitura é garantida

`tests/read_only.rs` falha se:

1. o módulo de teclado, mouse ou clipboard da dependência `windows` entrar no build, ou surgir dependência não revisada;
2. uma função nova do Windows for importada sem entrar na lista revisada;
3. aparecer no código palavra ligada a input, escrita, foco, processo, rede ou log;
4. houver código `unsafe` fora de `src/win32.rs`.

No Windows, o CI também procura funções proibidas no executável e lê uma janela de teste própria. Essa janela avisaria se algo mudasse. São verificações do código atual, não prova matemática nem auditoria externa.

O workspace proíbe `unsafe`. Este crate precisa dele para chamar o Windows, então usa `deny`, com exceção em um único módulo.

## Testar

```sh
cargo test -p windows-driver
```

Roda em qualquer sistema, sem rede. No Windows, o teste com janela real abre uma janela própria por alguns segundos:

```powershell
cargo test -p windows-driver --test live_windows -- --ignored
```

## O que ainda não funciona

- `doctor`, `observe`, `guide`, `stop` e `self-check` do `ossk-cli` continuam no simulador. Os comandos `windows ...` usam a janela real.
- Não há HUD, contorno na tela nem escolha visual de janela. O consentimento é uma pergunta no terminal, não o gesto físico no HUD que a policy pede.
- Não há captura de imagem, OCR, voz, MCP, daemon ou sinal de takeover físico.
- O driver não chama a policy. Quem chama é o crate `ossk-session`, usado pelo CLI. O exemplo `inspect` fala direto com o driver e serve só para desenvolvimento.
- WinForms, WPF e Edge foram testados. Faltam vários monitores, escalas de DPI, outros navegadores, WinUI, Electron, Windows 10 e Windows 11.
- Parte das suítes do G0 foi executada; veja [G0-RELATORIO.md](G0-RELATORIO.md). O gate continua aberto.

## Origem

Código escrito para este projeto a partir da documentação pública da Microsoft. Nada foi copiado dos repositórios estudados. Única dependência externa direta: [`windows`](https://crates.io/crates/windows), da Microsoft, MIT ou Apache-2.0.
