# Roadmap para o primeiro instalador Windows

O primeiro `.exe` ou MSI só pode ser publicado após todos os critérios abaixo. Um instalador não transforma automaticamente o projeto em agente autônomo.

## Gates obrigatórios

| Gate | Evidência exigida | Bloqueia release se falhar |
|---|---|---|
| Build reproduzível | build documentado, `Cargo.lock`, toolchain fixada e artefatos comparáveis | sim |
| CI | fmt, clippy, testes Rust e validação de schemas em Windows | sim |
| Driver real | capabilities declaradas e testes de ausência de input nesta etapa | sim |
| Segurança | policy bloqueia send/delete/install/purchase e contexto obsoleto | sim |
| Privacidade | sem listener/rede por padrão e logs sem dados D3 | sim |
| SBOM | SBOM por release, inventário de licenças e origem das dependências | sim |
| Assinatura | certificado de assinatura de código e identidade verificável | sim |
| Release verificável | hashes SHA-256, assinatura e instruções de verificação | sim |
| Atualização segura | canal explícito, assinatura, confirmação e rollback | sim |
| Rollback | versão anterior disponível e instrução testada de reversão | sim |

## Fases

1. **Desenvolvimento:** workspace Rust e simulador offline; sem instalador.
2. **Prévia técnica:** driver Windows somente observe/guide, sem input, distribuído apenas para testadores identificados.
3. **Beta assinada:** HUD local, stop, telemetria desligada, SBOM e testes de compatibilidade.
4. **Release pública:** todos os gates acima, processo de resposta a incidentes e canal de atualização seguro.

## Formato inicial

A escolha entre MSI e `.exe` deve ser decidida depois do app nativo. A primeira versão deve instalar no escopo do usuário, sem elevar privilégio salvo quando uma capability documentada exigir isso. Instaladores não podem ativar inicialização automática, serviço, porta de rede ou coleta sem consentimento explícito.

## Critério de parada

Se não for possível provar a integridade do artefato, a assinatura, a origem das dependências ou o comportamento de rollback, a publicação é bloqueada.
