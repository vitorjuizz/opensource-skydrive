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
cargo run --locked -p ossk-cli -- windows list
cargo run --locked -p ossk-cli -- observe
cargo run --locked -p ossk-cli -- guide
cargo run --locked -p ossk-cli -- self-check
```

`doctor` declara as capabilities do simulador. No Windows, `windows` constrói apenas o driver real de leitura e informa suas capabilities efetivas; se a UI Automation não estiver disponível, ela não é declarada. `windows list`, `windows observe` e `windows guide` usam janelas reais e estão descritos no [driver Windows](WINDOWS-DRIVER.md#executar).

Os comandos não abrem portas, não usam modelo de IA, não pedem chave de API e não injetam mouse, teclado ou clipboard.

## Usuário final

Ainda não instale como produto de uso diário. Não há:

- `.exe` ou MSI publicado;
- assinatura de código;
- atualização automática;
- HUD nativo;
- captura de tela/OCR;
- controle de mouse/teclado;
- consentimento por gesto físico em HUD; no CLI há só uma pergunta no terminal.

Quando houver release assinada, esta página será atualizada com checksum, assinatura, permissões requeridas, procedimento de atualização e rollback.
