# Instalação no Windows

O projeto está em fase de fundação. Ele **não possui instalador assinado** nem controla janelas reais nesta versão. O que pode ser executado é o workspace Rust com um simulador local e offline.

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
cargo run --locked -p ossk-cli -- observe
cargo run --locked -p ossk-cli -- guide
cargo run --locked -p ossk-cli -- self-check
```

`doctor` declara as capabilities do driver carregado. Nesta fase ele declara o simulador, não um driver Windows real. `windows` responde explicitamente que o driver real ainda não foi incluído.

Os comandos não abrem portas, não usam modelo de IA, não pedem chave de API e não injetam mouse, teclado ou clipboard.

## Usuário final

Ainda não instale como produto de uso diário. Não há:

- `.exe` ou MSI publicado;
- assinatura de código;
- atualização automática;
- driver Windows real;
- HUD nativo;
- captura de tela ou UI Automation reais;
- controle de mouse/teclado.

Quando houver release assinada, esta página será atualizada com checksum, assinatura, permissões requeridas, procedimento de atualização e rollback.
