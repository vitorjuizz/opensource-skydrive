# Auditoria inicial dos projetos prioritários

**Dono:** Claude. **Data da leitura:** 22 dez 2026. **Método:** leitura estática no commit indicado, sem compilar, instalar ou executar.

Segue o cartão do [PLANO-DE-AUDITORIA.md](PLANO-DE-AUDITORIA.md). É triagem técnica, **não parecer jurídico**. As licenças das dependências não foram verificadas uma a uma, e a identidade dos mantenedores não foi confirmada fora do GitHub.

## 1. Decisões

| Projeto | Licença | Decisão | Pode estudar | Pode incorporar |
|---|---|---|---|---|
| DeskDive | MIT OR Apache-2.0 | **Código permissivo possível** | Sim | Só após as condições da seção 2 |
| iCode Dive | Apache-2.0 | **Código permissivo possível**, por módulo | Sim | Só após as condições da seção 3 |
| OpenSkydive (aninstein) | GPL-3.0-only | **Isolamento GPL** | Sim | Não no core |
| NanoSkydive | MIT | **Código permissivo possível**, só no harness de testes | Sim | Não como driver de produto |
| Fast urPal | GPL-3.0 | **Isolamento GPL**; padrão de aprovação **rejeitado** | Sim | Não no core |

"Possível" quer dizer que a licença, em princípio, não impede. **Nenhum código está liberado para incorporação por este documento.**

Isolamento GPL aqui quer dizer: nenhum arquivo, trecho, prompt ou asset no core; uso só como referência de ideia. Rodar em processo separado depende de análise jurídica, porque a separação técnica, sozinha, não resolve toda obrigação.

## 2. DeskDive

| Item do cartão | Evidência |
|---|---|
| Upstream e commit | [`lymvista/DeskDive`](https://github.com/lymvista/DeskDive) em [`c1702349ab`](https://github.com/lymvista/DeskDive/tree/c1702349ab7a44d4620791fa909a64d99befdc9c) |
| Licença e avisos | `LICENSE-MIT`, `LICENSE-APACHE`, [`NOTICE`](https://github.com/lymvista/DeskDive/blob/c1702349ab7a44d4620791fa909a64d99befdc9c/NOTICE) e pasta `THIRD_PARTY_LICENSES` |
| Origem de terceiros | O NOTICE cita Freefall, open-skydive (Rust) e OPENDIVE; deste último, declara excluir a parte GPL |
| Stack | Rust, 389 pacotes no `Cargo.lock`; motores opcionais em Python |
| Superfícies | captura GDI no Windows, input, IPC local, MCP, ACP, gravação e rede para o provider escolhido |
| Dados | declara não ter telemetria; gravações em disco não são apagadas sozinhas, segundo a documentação |
| Testes e release | cerca de 1.600 funções de teste contadas; CI; assinatura Windows via SignPath e `SHA256SUMS`. SBOM não localizado |

**Pontos fortes no código**

- Distingue entrada injetada por [marcas do Windows](https://github.com/lymvista/DeskDive/blob/c1702349ab7a44d4620791fa909a64d99befdc9c/src/desktop/win32/input.rs#L32).
- Revisão com [prazo de 10 s](https://github.com/lymvista/DeskDive/blob/c1702349ab7a44d4620791fa909a64d99befdc9c/src/control/mod.rs#L552).
- Documenta que MCP e modelo não confirmam ações.

**Lacunas para o nosso uso**

- Não encontramos uso de UI Automation no código. Isso contraria nossa regra de UIA primeiro.
- [`requires_review`](https://github.com/lymvista/DeskDive/blob/c1702349ab7a44d4620791fa909a64d99befdc9c/src/control/gate.rs#L361) decide por lista de palavras. Em ação direta, clique por coordenada cai no caso que **não** pede revisão. Outras camadas podem cobrir isso; falta teste dinâmico. Nossa regra S-04 exige cartão.
- [A lista](https://github.com/lymvista/DeskDive/blob/c1702349ab7a44d4620791fa909a64d99befdc9c/src/control/gate.rs#L210) cobre poucos termos em português e não tem Pix, boleto ou transferir.

**Condições para incorporar:** SBOM e licenças das dependências; revisão dos trechos herdados do NOTICE; compilação reproduzida; suítes AV-APR, AV-STL e AV-TKO aprovadas; plano para UIA.

## 3. iCode Dive

| Item do cartão | Evidência |
|---|---|
| Upstream e commit | [`icodehq/icode-dive`](https://github.com/icodehq/icode-dive) em [`031b6c779c`](https://github.com/icodehq/icode-dive/tree/031b6c779c103e57aefb12d041a3adb7d69c72fb) |
| Licença e avisos | Apache-2.0; [`THIRD_PARTY_NOTICES.md`](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/THIRD_PARTY_NOTICES.md); arquivo `NOTICE` não localizado |
| Stack | sidecar Go, interface Electron e React, host Node |
| Superfícies | captura da janela ativa, UIA, input, JSON-RPC por stdio e socket ou named pipe local |
| Dados | declara não ter telemetria; `run.json`, `journal.jsonl` e frames na pasta local; regra de expiração não localizada |
| Testes e release | 245 funções de teste em Go contadas; CI; assinatura condicionada a segredo no release. SBOM não localizado |

**Pontos fortes no código**

- Modo [`review` por padrão](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/config/config.go#L122).
- UIA com ocultação de campo de senha e revalidação do elemento.
- Verificação posterior com três resultados: confirmado, contradito e incerto.

**Lacunas para o nosso uso**

- Prazo de aprovação de [5 minutos](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/service/approval.go#L26) no broker e de [60 s](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/live/tool_bridge.go#L27) no modo ao vivo. Acima do nosso limite.
- O código trata [decisão de aprovação falada](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/live/providers/qwen.go#L1731). Nossa regra proíbe aprovação por voz.
- [A classificação destrutiva](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/policy/policy.go#L216) usa palavras em inglês, e uma entrada que não pode ser interpretada não é marcada como destrutiva. No modo auto, isso pode liberar a ação. Nossa regra POL-04 faz o oposto.
- Existe opção para [ignorar a classe de risco](https://github.com/icodehq/icode-dive/blob/031b6c779c103e57aefb12d041a3adb7d69c72fb/sidecar/internal/policy/policy.go#L34), descrita como recurso de avaliação. Não pode existir em build de produto.

**Condições para incorporar:** preservar licença e avisos; registrar arquivos alterados; SBOM; reescrever aprovação e classificação conforme nossas regras. Melhores candidatos a estudo: journal, verificação e leitura de UIA.

## 4. OpenSkydive (aninstein)

| Item do cartão | Evidência |
|---|---|
| Upstream e commit | [`aninstein/openskydive`](https://github.com/aninstein/openskydive) em [`ab4a8a0969`](https://github.com/aninstein/openskydive/tree/ab4a8a0969f80c337cf8af92b612470d2488294d) |
| Licença e avisos | `GPL-3.0-only` no `package.json`; [`NOTICE.md`](https://github.com/aninstein/openskydive/blob/ab4a8a0969f80c337cf8af92b612470d2488294d/NOTICE.md) com componentes MIT de Freefall, dsh-pet e EdgeGlow |
| Stack | Node, Swift nativo, Playwright; dependências Python no runtime; Mac |
| Superfícies | captura, input, MCP, CLI, daemon por socket, navegador, agendador e download de modelos |
| Dados | CLI e MCP gravam resumo de tarefas em disco [por padrão](https://github.com/aninstein/openskydive/blob/ab4a8a0969f80c337cf8af92b612470d2488294d/README.md#L145); há variável para desligar |
| Testes e release | pasta de testes presente; **nenhum CI no repositório**; release em pacote e Homebrew. SBOM não localizado |

**Atenção à identidade:** o levantamento original do MAPA associava este repositório ao item "Anil Matcha". São projetos diferentes; o de Anil Matcha é `Anil-matcha/open-skydive`, MIT. Esta auditoria cobre o que o DOSSIER analisou.

**O que aproveitar como ideia:** apontar antes de clicar, conferir depois, não repetir ação pendente após queda e bloquear URL com credencial.

**O que evitar:** journal com texto por padrão e [regra de risco por expressão](https://github.com/aninstein/openskydive/blob/ab4a8a0969f80c337cf8af92b612470d2488294d/src/browser.mjs#L8) em dois idiomas como proteção principal.

Os componentes MIT dentro dele devem ser avaliados **na origem**, não copiados daqui.

## 5. NanoSkydive

| Item do cartão | Evidência |
|---|---|
| Upstream e commit | [`TianyuCodings/NanoSkydive`](https://github.com/TianyuCodings/NanoSkydive) em [`2b945f06a3`](https://github.com/TianyuCodings/NanoSkydive/tree/2b945f06a3acd4b567d4beb5f7590cbd526807ac) |
| Licença e avisos | MIT, Tianyu Chen; sem arquivo de terceiros |
| Stack | cerca de 1.240 linhas de Python; `uv.lock` presente; Mac e Linux |
| Superfícies | captura, input e rede para o provider |
| Dados | tela vai ao provider; endereço padrão é [OpenRouter](https://github.com/TianyuCodings/NanoSkydive/blob/2b945f06a3acd4b567d4beb5f7590cbd526807ac/nano.py#L123) |
| Testes e release | 55 testes contados; CI em Linux e Mac com modelos falsos; sem release assinado |

**Ponto forte:** simulação por padrão, limites de passos, tempo e custo, e interface `observe` e `act` pequena. Serve ao simulador e ao harness.

**Lacunas:** não há aprovação por ação. A proteção é uma [lista de comandos proibidos](https://github.com/TianyuCodings/NanoSkydive/blob/2b945f06a3acd4b567d4beb5f7590cbd526807ac/desktop.py#L16) que o próprio autor chama de tripwire, não de sandbox, e que uma opção desliga. Sem Windows e sem UIA.

**Condições para incorporar no harness:** manter aviso MIT, nunca ligar ao driver real e remover a opção que desliga proteções.

## 6. Fast urPal

| Item do cartão | Evidência |
|---|---|
| Upstream e commit | [`Sh1fuIs/urPal`](https://github.com/Sh1fuIs/urPal) em [`a2a38d3684`](https://github.com/Sh1fuIs/urPal/tree/a2a38d3684416df094fe8e86f36dfcb1d5e47502) |
| Licença e avisos | GPL-3.0; `backend/LICENSE.txt` é aviso da Microsoft para componente redistribuído; inventário de terceiros não localizado |
| Stack | Python, C# e interface web; Windows |
| Superfícies | UIA, input, terminal, arquivos, extensão do Chrome, Discord, controle por celular e servidor em [loopback](https://github.com/Sh1fuIs/urPal/blob/a2a38d3684416df094fe8e86f36dfcb1d5e47502/backend/server.py#L428) |
| Dados | declara não ter telemetria; histórico e memória locais; Gemini, busca, clima, GitHub e relay opcional do celular |
| Testes e release | cerca de 1.200 testes contados; **nenhum workflow de CI no repositório**. Assinatura e SBOM não localizados |

**O que aproveitar como ideia:** UIA antes de visão, preservar o cursor do usuário, cópia de segurança antes de alterar arquivo e detecção de foco em senha.

**Rejeitado, mesmo como ideia, para o MVP**

- [Aprovação pelo celular](https://github.com/Sh1fuIs/urPal/blob/a2a38d3684416df094fe8e86f36dfcb1d5e47502/remote/README.md), via relay.
- [Autopilot](https://github.com/Sh1fuIs/urPal/blob/a2a38d3684416df094fe8e86f36dfcb1d5e47502/backend/autopilot.py), que dispensa cartões em aplicativo confiado.
- [Atalho global](https://github.com/Sh1fuIs/urPal/blob/a2a38d3684416df094fe8e86f36dfcb1d5e47502/backend/ApprovalKeys.cs#L15) para aprovar. O autor já exige clique nos cartões arriscados, mas não verificamos se o atalho distingue tecla física de injetada.

## 7. O que falta auditar

| Pendência | Vale para | Responsável |
|---|---|---|
| SBOM e licença de cada dependência | DeskDive, iCode Dive, NanoSkydive | Claude, com ferramenta no CI do Codex |
| Compilação em máquina descartável e comparação com o release | DeskDive, iCode Dive | Codex |
| Tráfego de rede real | todos que forem executados | Codex |
| Histórico completo e autoria de trechos | DeskDive, iCode Dive | Claude |
| Parecer sobre GPL em processo separado | OpenSkydive, Fast urPal | Mantenedor, com advogado |
| Cartão do LowFly (`tombemol/lowfly`), fork Windows do DeskDive com UIA e pt-BR | candidato novo | Claude |
