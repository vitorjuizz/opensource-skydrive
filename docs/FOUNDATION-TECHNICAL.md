# Fundação técnica — Marco 0

O workspace Rust introduz contratos executáveis sem controle real do desktop. Ele funciona offline e não abre portas, não chama providers e não contém injeção de mouse/teclado.

## Componentes

- `core-types`: contratos e correlação obrigatória.
- `policy`: motor determinístico de bloqueio; risco consequencial/sensível não é liberado.
- `driver-api`: boundary de driver sem trait de input nesta fase.
- `simulator`: driver Windows-shaped determinístico para guia, observação e stop.
- `cli`: demonstração dos comandos permitidos.
- `schemas/v1`: contrato JSON externo para propostas, eventos e erros.

## Regras da policy no Marco 0

- A classe vem de `kind`. O campo `risk` é uma dica não confiável: só pode elevar.
- `Purchase` é sempre bloqueado, antes de qualquer outra verificação.
- `Send`, `Delete` e `Install` são bloqueados com qualquer `risk`.
- `Click`, `TypeText` e `KeyCombo` são bloqueados nesta fase.
- Tentativa bloqueada ou obsoleta também conta no limite de passos. Chave de idempotência repetida é recusada, mesmo depois de um bloqueio.
- `Guide` exige `target_id`.
- Depois de `stop`, o driver recusa tudo com `Stopped`. Uma nova sessão usa um novo driver.
- `self-check` executa as verificações e sai com código 2 se alguma falhar.

Mudança incompatível nos schemas v1, ainda sem consumidores: eventos não aceitam mais campos extras. Isso evita que conteúdo de tela entre no journal por engano.

## Executar

Instale Rust estável e rode na raiz:

```sh
cargo test --workspace
cargo run -p ossk-cli -- doctor
cargo run -p ossk-cli -- guide
cargo run -p ossk-cli -- self-check
```

## Capabilities reais nesta etapa

O driver entregue é um simulador offline. Ele declara enumeração de janela, observação, árvore de acessibilidade, guide overlay conceitual e sinal de takeover. Não declara e não implementa captura real, UI Automation real, HUD nativo, input injection ou listener de rede.

O próximo driver Windows deve implementar apenas enumeração/observação/UIA e guide-only, preservando a mesma API e os mesmos bloqueios da policy.

Atualização: o crate `windows-driver` implementa essa leitura em janelas reais, sem desenhar na tela. Consulte [WINDOWS-DRIVER.md](WINDOWS-DRIVER.md). No Windows, `ossk-cli windows` cria somente o driver e mostra suas capabilities reais; os comandos de operação continuam no simulador.
