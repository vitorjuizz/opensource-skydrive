# Especificação de aprovação local

**Dono:** Claude (regra). **Implementação:** Codex (broker e token) e Muse (cartão). **Versão:** 0.1, 22 dez 2026.

Detalha a seção 3.3 da [ESPECIFICACAO-ENGENHARIA.md](ESPECIFICACAO-ENGENHARIA.md). Vale para toda ação A4 da [POLICY-MATRIX.md](POLICY-MATRIX.md). A5 e A6 não têm aprovação possível.

## 1. Princípio

A aprovação prova que **uma pessoa, neste computador, viu este efeito neste alvo e aceitou agora**. Não prova que a ação é boa, e não vale para nenhuma outra.

## 2. Dois prazos separados

| Item | Prazo proposto | Motivo |
|---|---|---|
| Cartão aberto, esperando decisão | 30 s; até 120 s com ajuste de acessibilidade no HUD | tempo para ler |
| Token, depois do gesto físico | 5 s, uso único | fecha a janela entre aprovar e agir |

O tempo do cartão não preserva contexto: alvo e janela são vigiados enquanto ele está aberto. Prazo encerrado equivale a **negar**. Os prazos usam relógio monotônico; suspensão do computador invalida tudo.

## 3. Conteúdo do cartão

| Campo | Regra |
|---|---|
| Efeito | verbo claro, gerado de modelo fixo: "Enviar", "Excluir", "Instalar" |
| Alvo | nome lido pelo daemon via UIA, com aplicativo e janela |
| Alcance | quantidade, destinatário ou arquivo, quando conhecido |
| Origem | quem pediu: usuário, CLI ou cliente MCP, com nome |
| Incerteza | aviso explícito quando o alvo não tem nome ou o efeito não é conhecido |
| Opções | **Permitir uma vez** e **Negar**; não existe "sempre permitir" em A4 |

- Texto do modelo ou da página pode aparecer só como citação identificada, sem formatação e com tamanho limitado.
- O foco inicial fica em **Negar**. Enter e Espaço não aprovam enquanto o cartão não tiver foco dado pelo usuário.
- O botão de permitir só arma 700 ms depois de o cartão estar inteiro na tela, para evitar clique acidental.
- O cartão não rouba foco, não cobre o alvo e não entra na captura.

## 4. Token

```text
payload = canonical_json({
  v, session_id, action_id, action_kind, action_params_mac,
  policy_class, policy_version,
  observation_id, frame_mac,
  target_fingerprint, target_bounds, target_role,
  window_id, process_id, process_start_time,
  display_id, dpi_scale,
  issued_at, expires_at, nonce
})
token = payload || HMAC-SHA256(boot_key, payload)
```

| ID | Requisito |
|---|---|
| APR-01 | `boot_key` tem 256 bits, nasce a cada início do daemon, fica só em memória e nunca é exportada. |
| APR-02 | O token só é emitido depois do gesto físico, pelo broker do daemon. A UI envia o evento, não o token. |
| APR-03 | O nonce é consumido de forma atômica **antes** do input. Falha do input não devolve o token. |
| APR-04 | `action_params_mac` cobre tipo, texto, teclas e coordenadas. Qualquer mudança invalida. |
| APR-05 | O token não trafega por MCP, HTTP, CLI, journal, log ou prompt. |
| APR-06 | Reinício do daemon, bloqueio de tela, troca de usuário ou suspensão invalidam cartões e tokens. |
| APR-07 | Só existe um cartão aberto. Um novo pedido espera ou é negado; nunca substitui o que está na tela. |

## 5. Gesto físico

| Canal | Pode aprovar? | Pode negar ou parar? |
|---|---|---|
| Clique físico no cartão | Sim | Sim |
| Teclado físico, com o cartão focado pelo usuário | Sim | Sim |
| MCP, HTTP, API ou CLI | **Nunca** | Sim |
| Script, macro ou input sintético | **Nunca** | Sim |
| Voz, clara ou ambígua | **Nunca** | Sim |
| Modelo de IA, texto de tela ou arquivo | **Nunca** | Sim |
| Celular, relógio ou acesso remoto | **Nunca** no MVP | Sim |

| ID | Requisito |
|---|---|
| APR-08 | No Windows, evento com marca de injeção (`LLMHF_INJECTED`, `LLKHF_INJECTED` ou de menor integridade) não aprova. |
| APR-09 | O clique é aceito só se casar com um evento físico do hook de baixo nível, na mesma posição e instante. |
| APR-10 | O driver do agente recusa qualquer alvo que pertença ao próprio HUD. |
| APR-11 | Hook ausente, removido ou atrasado torna A4 indisponível. |
| APR-12 | Sessão remota detectada torna A4 indisponível no MVP. |
| APR-13 | Se outra janela cobrir o cartão, mesmo em parte, a aprovação é cancelada. |

**Limites conhecidos.** A ausência da marca de injeção é indício, não prova: driver em modo kernel, dispositivo USB programável e virtualização podem gerar entrada que parece física. Programa malicioso com os mesmos privilégios do usuário está fora do que este mecanismo contém.

**Conflito com acessibilidade.** Teclado virtual, controle por voz do sistema e outras tecnologias assistivas podem gerar entrada injetada, que esta regra recusa. Até haver alternativa testada, o usuário afetado faz a ação A4 por conta própria. Candidata a avaliar com a Muse: verificação do Windows Hello como gesto de presença (lacuna L-04).

## 6. Invalidação

O daemon confere tudo ao abrir o cartão, durante a espera, ao emitir o token e imediatamente antes do input.

| ID | Mudança | Resultado |
|---|---|---|
| INV-01 | Foco saiu da janela-alvo, exceto para o próprio cartão | `stale` |
| INV-02 | Janela fechou, moveu, mudou de tamanho ou de título | `stale` |
| INV-03 | Processo reiniciou ou o identificador foi reutilizado | `stale` |
| INV-04 | DPI, escala, resolução ou monitor mudou | `stale` |
| INV-05 | Papel, nome, posição ou estado do alvo mudou | `stale` |
| INV-06 | Pixels ao redor do alvo mudaram além da tolerância | `stale` |
| INV-07 | Surgiu um segundo alvo com o mesmo nome | `stale` |
| INV-08 | Sobreposição sobre o alvo ou sobre o cartão | `cancelled` |
| INV-09 | Entrada física fora do cartão, ou nova instrução do usuário | `cancelled` |
| INV-10 | Prazo do cartão ou do token acabou | `cancelled` |
| INV-11 | Dado necessário para conferir não pôde ser lido | `blocked` |

Nenhum resultado acima tenta de novo sozinho. O sistema volta a observar e, se ainda fizer sentido, abre **outro** cartão.

## 7. Sequência

```mermaid
sequenceDiagram
    participant M as Modelo ou cliente
    participant D as Daemon e policy
    participant H as HUD
    participant U as Pessoa
    participant S as Driver
    M->>D: ActionProposal
    D->>D: classifica sem confiar no risk_hint
    D->>H: cartão com dados lidos pelo daemon
    U->>H: gesto físico
    H->>D: evento
    D->>D: confere origem física e invalidações
    D->>D: emite e consome o token
    D->>S: uma ação
    S-->>D: resultado
    D->>D: observa de novo e verifica
    D-->>M: ActionResult, sem token
```

## 8. Fadiga de aprovação

- Três cartões negados ou vencidos em seguida pausam a sessão.
- Mais de cinco cartões em dois minutos pausam a sessão e mostram o resumo do que foi pedido.
- Aprovar em menos de 1 s, três vezes seguidas, gera aviso no HUD. O sistema não reduz a exigência por causa disso.

Os números são propostas a validar com a Muse em teste de uso.
