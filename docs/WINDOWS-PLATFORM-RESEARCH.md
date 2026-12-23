# Pesquisa de plataforma Windows — observação segura

**Escopo:** evidência técnica para o driver Windows futuro. Este documento não implementa captura, UI Automation, input, listener de rede ou automação.

## Classificação de evidência

- **Fato documentado:** declarado pela documentação oficial vinculada.
- **Decisão do projeto:** comportamento que o core deve adotar.
- **A medir:** hipótese que só pode virar requisito após teste em hardware e versões de Windows suportadas.

## UI Automation (UIA)

**Fato documentado.** UI Automation expõe elementos como objetos `IUIAutomationElement`, com tipo de controle, propriedades e padrões; a árvore tem o desktop como raiz. É uma fonte semântica preferível a pixels quando disponível. A documentação também alerta que `AutomationId` não é globalmente único e que alvos dinâmicos dificultam sincronização. [Visão geral](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-uiautomationoverview), [especificação](https://learn.microsoft.com/en-us/windows/win32/winauto/ui-automation-specification) e [testes](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-usefortesting).

**Decisão do projeto.** Um alvo deve ser identificado por janela + processo + papel + nome normalizado + cadeia de ancestrais + bounds + observação. `AutomationId` nunca basta sozinho. O driver inicial só lê essa informação e devolve `CapabilityUnavailable` quando UIA não estiver disponível.

**A medir.** Cobertura de UIA em Win32, WPF, WinUI, Electron, navegador, canvas e aplicativos elevados; latência de leitura; eventos perdidos; e estabilidade após atualização da árvore.

## Windows Graphics Capture (WGC)

**Fato documentado.** `Windows.Graphics.Capture` pode adquirir frames de monitor ou janela; o fluxo de seleção pode usar UI segura do sistema e o Windows desenha borda de notificação ao redor do item capturado. `GraphicsCaptureSession::IsSupported` permite verificar suporte. [Captura de tela](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) e [API](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession).

**Decisão do projeto.** WGC não entra nesta etapa. Quando existir, a capability será opt-in, por janela escolhida fisicamente, com indicador visível, hash do frame e retenção desligada por padrão. Falha de suporte ou permissão reduz para UIA/guide, nunca para captura alternativa silenciosa.

**A medir.** Janela minimizada, conteúdo protegido, HDR, cursor, border, escala, múltiplos monitores, consumo de GPU/RAM e exclusão confiável do HUD.

## DPI e múltiplos monitores

**Fato documentado.** A documentação de captura exige respeitar tamanho/formato dos frames, e UIA expõe bounds da tela; esses dados pertencem a sistemas de coordenadas que podem mudar com monitor, escala ou janela.

**Decisão do projeto.** Toda observação espacial carregará: identificação de monitor, bounds, escala e geração de layout. Qualquer divergência antes de uma futura ação será `stale`. O benchmark offline contém o caso de mudança de DPI; ele não substitui teste no Windows.

**A medir.** Conversão entre coordenadas físicas e lógicas, arrasto entre monitores, orientação, docking, RDP e alteração de escala durante sessão.

## UAC, UIPI, processos elevados e desktop protegido

**Fato documentado.** UIPI limita interação entre processos de níveis de integridade diferentes; automação pode falhar contra aplicativo elevado, desktop bloqueado, prompt UAC, RDP minimizado e protetor de tela. [Limites UIPI](https://learn.microsoft.com/en-us/troubleshoot/power-platform/power-automate/desktop-flows/ui-automation/uipi-issues). A documentação de UAC explica que UIPI impede processos menos privilegiados de enviar mensagens ou instalar hooks em processos mais privilegiados. [UAC/UIAccess](https://learn.microsoft.com/en-us/windows/security/threat-protection/security-policy-settings/user-account-control-allow-uiaccess-applications-to-prompt-for-elevation-without-using-the-secure-desktop).

**Decisão do projeto.** O driver não pede elevação, não usa `uiAccess`, não tenta operar desktop protegido e não tenta contornar UIPI. Detectar integridade incompatível, UAC, sessão bloqueada ou desktop protegido deve declarar capability ausente e pausar.

**A medir.** Qual metadado pode ser lido com segurança em cada estado e se a detecção falha de modo fechado.

## Named Pipes por usuário

**Fato documentado.** Named Pipes aplicam verificações de segurança; o descritor controla servidor e cliente. Pipes podem estar acessíveis remotamente se o servidor aceitar isso, e a Microsoft recomenda negar `NT AUTHORITY\\NETWORK` para uso local. [Named Pipes](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipes) e [ACLs](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights).

**Decisão do projeto.** O daemon futuro usará IPC local somente depois de revisão própria: nome aleatório por sessão, ACL explícita para o SID do usuário/logon atual, negação para rede e autenticação de mensagem. Nenhuma pipe, socket ou porta existe no Marco 0.

**A medir.** Conexão cruzada entre usuários, serviços, sessões RDP e processos com token diferente; tentativa de namespace squatting; reconexão após logout.

## Takeover e parada

**Fato documentado.** Windows restringe hooks e interação conforme integridade/UIPI; a documentação acima não fornece uma prova geral de “origem física” de input para qualquer processo.

**Decisão do projeto.** Nesta fase, `PhysicalTakeoverSignal` do simulador é somente contrato. O produto não alegará detectar input físico no Windows até uma bancada medir falsos positivos/negativos. `Esc Esc`, botão Stop e parada por hardware são requisitos futuros, não capabilities atuais.

**A medir.** Latência p50/p95/máxima de stop, teclas presas, mouse em movimento, input sintético, teclado remoto, IME, RDP e acessibilidade.

## Matriz de capability do futuro driver

| Capability | Estado atual | Pré-condição para declarar suporte |
|---|---|---|
| Enumerar janelas reais | ausente | teste em Windows e isolamento por usuário |
| Ler árvore UIA | ausente | UIA por janela + bounds + tratamento de falha |
| Capturar janela | ausente | consentimento WGC, indicador e teste de privacidade |
| Guide overlay | conceitual no simulador | HUD nativo que não capture foco |
| Takeover físico | contrato no simulador | bancada com métricas e revisão independente |
| Input | bloqueado | fora deste marco |
| IPC local | ausente | ACL, autenticação e testes de ataque |
