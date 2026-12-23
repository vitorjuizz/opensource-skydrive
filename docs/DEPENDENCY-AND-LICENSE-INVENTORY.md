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
