# Fundação técnica — Marco 0

O workspace Rust introduz contratos executáveis sem controle real do desktop. Ele funciona offline e não abre portas, não chama providers e não contém injeção de mouse/teclado.

## Componentes

- `core-types`: contratos e correlação obrigatória.
- `policy`: motor determinístico de bloqueio; risco consequencial/sensível não é liberado.
- `driver-api`: boundary de driver sem trait de input nesta fase.
- `simulator`: driver Windows-shaped determinístico para guia, observação e stop.
- `cli`: demonstração dos comandos permitidos.
- `schemas/v1`: contrato JSON externo para propostas, eventos e erros.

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
