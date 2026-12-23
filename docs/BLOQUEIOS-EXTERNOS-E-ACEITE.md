# Bloqueios externos e aceite do mantenedor

**Estado em 22 dez 2026:** este arquivo separa itens que o repositório pode preparar daqueles que só podem ser concluídos com recurso, conta, equipamento ou decisão fora do código. Nenhum item abaixo está concluído por esta documentação.

## O que já pode ser feito no repositório

- Compilar e testar o workspace offline.
- Listar, observar por UI Automation e usar guide sem mutar a aplicação, apenas no Windows.
- Falhar fechado se UI Automation, janela, contexto ou capability não estiverem disponíveis.
- Produzir um pacote de desenvolvimento **não assinado**.

Isso não autoriza input real, distribuição pública, provider remoto, rede local ou uso diário.

## Bloqueios que exigem o mantenedor ou uma conta externa

| ID | Bloqueio | Ação necessária | Evidência mínima para fechar | Gate afetado |
|---|---|---|---|---|
| EXT-01 | Assinatura do primeiro `.exe`/MSI | adquirir/configurar certificado de assinatura e segredo de CI com acesso restrito | artefato assinado, verificação em máquina limpa e procedimento de revogação | G3 |
| EXT-02 | Release verificável | definir identidade de release, canal, retenção de chaves e responsável por rollback | SBOM, checksum, atestado, release candidato e teste de rollback | G3 |
| EXT-03 | Bancada Windows real | disponibilizar computador Windows e aplicativos de teste próprios, com dois monitores e escalas DPI | relatório repetível de AV-UIA, AV-STL e AV-TKO com ambiente registrado | G1 |
| EXT-04 | Teste de takeover físico | operador humano ou dispositivo USB de teste controlado | medições de AV-TKO-01 a AV-TKO-04; nenhuma tecla/botão preso | G1 |
| EXT-05 | Relato privado de vulnerabilidade | ativar recurso de *private vulnerability reporting* nas configurações do GitHub | tela/configuração ativa e teste de encaminhamento descrito | G3 |
| EXT-06 | Nome e identidade pública | escolher nome que não use “SkyDrive”, “Skydive” ou marca de terceiros e verificar disponibilidade jurídica/domínio | decisão escrita e revisão jurídica/registral proporcional | G3 |
| EXT-07 | Privacidade, licenças e termos | revisão jurídica independente de política de dados, GPL e distribuição com providers | parecer/aceite do mantenedor; lista de obrigações por release | G3 |
| EXT-08 | Provider remoto e planos existentes | confirmar por escrito os termos atuais de cada provider e o uso permitido para distribuição | registro datado em `docs/PROVEDORES-VERIFICACAO.md` com fonte oficial | G3 |
| EXT-09 | Acessibilidade e uso real | recrutar participantes voluntários e obter consentimento para pesquisa | resultados anonimizados do plano de usabilidade, sem conteúdo de tela real | G2 |

## Ordem recomendada

1. **EXT-03 e EXT-04:** concluir a evidência de leitura segura e de parada antes de existir input.
2. **EXT-05:** habilitar a rota de divulgação responsável desde já.
3. **EXT-01 e EXT-02:** só iniciar depois de G0/G1 e de uma versão de produto definida.
4. **EXT-06 a EXT-09:** fechar antes de divulgação pública, provider remoto ou ações de alto impacto.

## Regra de evidência

- Um link para CI não substitui teste no equipamento declarado.
- Uma intenção de compra de certificado não equivale a assinatura.
- Uma declaração de modelo não substitui termo oficial do provider.
- Falta de evidência mantém o item aberto.
- Nenhum aceite externo libera automaticamente input: os gates do [REGISTRO-DE-RISCOS.md](../REGISTRO-DE-RISCOS.md) continuam cumulativos.

## Aceite pendente do G0

Depende só de decisão do mantenedor, com base em [G0-RELATORIO.md](G0-RELATORIO.md):

1. Aceitar ou recusar a correção da L-17.
2. Manter WinUI no G0 ou adiar para o G1, por escrito.
3. Aceitar a auditoria do Windows como prova da AV-PRI-01 ou exigir captura de pacotes.
4. Indicar quem revisa sem ter escrito o código.
