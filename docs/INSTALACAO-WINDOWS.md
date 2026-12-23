# Instalação no Windows

O projeto está em fase de fundação. Ele **não possui instalador assinado** nem controla o computador. O workspace inclui um simulador local/offline e, no Windows, um driver real de leitura e guide sem input.

## Desenvolvimento local

Pré-requisitos:

- Windows 10 ou 11;
- Git;
- Rust 1.85.1, instalado por `rustup`;
- PowerShell ou terminal compatível.

Na raiz do clone:

```powershell
rustup toolchain install 1.85.1 --profile minimal --component clippy,rustfmt
git clone https://github.com/vitorjuizz/opensource-skydrive.git
cd opensource-skydrive
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python scripts/validate_schemas.py
cargo run --locked -p ossk-cli -- doctor
cargo run --locked -p ossk-cli -- windows
cargo run --locked -p ossk-cli -- observe
cargo run --locked -p ossk-cli -- guide
cargo run --locked -p ossk-cli -- self-check
```

`doctor` declara as capabilities do simulador. No Windows, `windows` constrói apenas o driver real de leitura e informa suas capabilities efetivas; se a UI Automation não estiver disponível, ela não é declarada. Para listar, observar e guiar uma janela real, use os comandos do [driver Windows](WINDOWS-DRIVER.md#executar).

Os comandos não abrem portas, não usam modelo de IA, não pedem chave de API e não injetam mouse, teclado ou clipboard.

## Usuário final

Ainda não instale como produto de uso diário. Não há:

- `.exe` ou MSI publicado;
- assinatura de código;
- atualização automática;
- HUD nativo;
- captura de tela/OCR;
- controle de mouse/teclado;
- fluxo de consentimento local para abrir a observação real no produto.

Quando houver release assinada, esta página será atualizada com checksum, assinatura, permissões requeridas, procedimento de atualização e rollback.
