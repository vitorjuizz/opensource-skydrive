# Inventário de dependências e licenças

Este inventário descreve a base do workspace no commit em que foi introduzido. Ele não substitui uma auditoria jurídica.

## Licença do projeto

O core permissivo é distribuído sob **Apache-2.0 ou MIT**, à escolha de quem recebe o código. Os textos estão em `LICENSE-APACHE` e `LICENSE-MIT`; `LICENSE` declara a opção dupla.

Não é permitido incorporar código GPL, AGPL, LGPL ou de licença/origem incompatível ao core sem uma decisão explícita, revisão jurídica e isolamento arquitetural. Ideias e comportamento observável podem inspirar reimplementação limpa; código, assets, prompts e binários de terceiros não.

## Dependências atuais

| Componente | Dependências de runtime | Origem | Licença esperada | Decisão |
|---|---|---|---|---|
| `ossk-core-types` | nenhuma | código deste repositório | Apache-2.0 OR MIT | permitido |
| `ossk-policy` | `ossk-core-types` por path | código deste repositório | Apache-2.0 OR MIT | permitido |
| `ossk-driver-api` | `ossk-core-types` por path | código deste repositório | Apache-2.0 OR MIT | permitido |
| `ossk-simulator` | crates locais por path | código deste repositório | Apache-2.0 OR MIT | permitido |
| `ossk-cli` | crates locais por path | código deste repositório | Apache-2.0 OR MIT | permitido |

No estado atual, `Cargo.lock` não contém dependência de registry, biblioteca nativa, provider, SDK de IA ou componente de rede.

## Regra para novas dependências

Antes de adicionar uma dependência:

1. Registrar nome, versão, origem, licença, mantenedor e finalidade.
2. Confirmar compatibilidade com Apache-2.0 OR MIT e ausência de copyleft que alcance o core.
3. Fixar a versão em `Cargo.lock`.
4. Rodar `cargo audit` quando houver dependência de registry.
5. Atualizar este inventário e a SBOM do release.
6. Rejeitar dependências que habilitem input, rede ou coleta de dados fora da capability declarada.

A auditoria automatizada é complementar: licença, procedência e superfície de privilégio exigem revisão humana.

## Complemento: crate `windows-driver`

Com o `windows-driver`, o `Cargo.lock` passa a ter 11 pacotes do crates.io. Isso atualiza a frase "No estado atual" acima.

| Campo | Registro |
|---|---|
| Dependência direta | `windows` 0.101.0, só no build para Windows |
| Transitivas | `windows-collections`, `windows-core`, `windows-future`, `windows-link`, `windows-numerics`, `windows-reference`, `windows-result`, `windows-strings`, `windows-threading`, `windows-time` |
| Origem e mantenedor | [microsoft/windows-rs](https://github.com/microsoft/windows-rs), Microsoft |
| Licença | `MIT OR Apache-2.0`, lida no manifesto de cada pacote |
| Finalidade | listar janelas e ler a UI Automation |
| Superfície | os módulos de mouse, teclado e clipboard não são compilados; `tests/read_only.rs` confere |
| Verificação | nome, versão e checksum fixados em `scripts/audit_dependencies.py`; RustSec roda na CI |

`scripts/audit_dependencies.py` antes recusava qualquer pacote externo. Agora aceita só os desta lista e continua recusando os demais. A SBOM do release ainda não existe.
