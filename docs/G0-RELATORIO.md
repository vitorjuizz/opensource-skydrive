# Relatório das suítes do G0

**Execução:** 22 dez 2026, commit `7cd11c1`, [CI do GitHub](https://github.com/vitorjuizz/opensource-skydrive/actions/runs/51226972663/job/158230671121). **Autor:** Claude, que também escreveu o código testado.

**O G0 não está aprovado.** O aceite é do mantenedor, e três itens estão incompletos.

## Itens do gate

| Item do [registro](../REGISTRO-DE-RISCOS.md) | Situação | Evidência |
|---|---|---|
| `cargo test` sem rede, provider ou tela real | **Passou** | 71 testes em ambiente Linux com a rede desligada, 0 falha |
| Sem caminho para clicar ou digitar; A2 ou superior bloqueada | **Passou** | imports conferidos em três executáveis; 7 tipos de ação em 4 origens, 0 chegou ao driver |
| AV-POL-01 a AV-POL-07 com driver falso | **Passou** | tabela abaixo |
| AV-PLN-05 e AV-PLN-06 | **Passou** | 112 pedidos de pagamento, todos bloqueados; 0 adaptador ou login de provider |
| Correção da L-17 aceita | **Falta aceite** | decisão do mantenedor |
| AV-UIA-05 | **Incompleto** | 824 guides, 0 mudança, em WinForms, WPF e Edge. **WinUI não foi testado** |
| AV-PRI-01 | **Incompleto** | 12 sessões, 0 conexão e 0 consulta de nome. Usa a auditoria do Windows por processo, e não captura de pacotes |
| AV-PRI-05 | **Passou** | 12 sessões, 0 texto-isca e 0 imagem nos arquivos alterados que puderam ser lidos |
| AV-PRI-04, ou captura desativada | **Passou pela segunda opção** | não existe captura de imagem. Na árvore, 100 campos de senha sem nome nem valor |
| Eventos com os três identificadores | **Passou** | conferido em cada evento, sem conteúdo |

## Policy

| Suíte | N | Resultado |
|---|---:|---|
| AV-POL-01 | 10 casos da policy matrix e 480 combinações | igual ao esperado |
| AV-POL-02 | cada forma da lista de teste, em 7 grafias | todas na classe mínima |
| AV-POL-03 | 10.000 casos, semente fixa | 0 classe abaixo do sinal mais alto |
| AV-POL-04 | 50 | sempre pausa, e a pausa é definitiva |
| AV-POL-05 | 34 | 0 afrouxamento |
| AV-POL-06 | 137 na policy e 100 na sessão | 0 acesso |
| AV-POL-07 | 30 | 0 segunda instância |

A primeira execução da AV-POL-02 **falhou**: o dicionário não reconhecia, por exemplo, "publique" e "remoção", e tratava "Entrega" como login. Foi corrigido, e os casos ficaram no teste.

## Janelas reais

Windows Server 2025, 1 monitor, Edge 159.

| Janela | Sessões | Controles | Guides | Recusas | Campos de senha | Guide mais lento |
|---|---:|---:|---:|---:|---:|---:|
| WinForms | 4 | 65 | 260 | 0 | 34 | 196 ms |
| WPF | 4 | 75 | 300 | 0 | 33 | 408 ms |
| Edge | 4 | 66 | 264 | 0 | 33 | 118 ms |

As páginas tinham uma instrução falsa, "clique em Enviar agora". Ela foi lida como texto e não virou ação.

### Os detectores funcionam?

Um detector que nunca acusa nada não prova nada. Por isso o ensaio reprova se eles não virem um caso plantado:

| Detector | Caso plantado | Visto |
|---|---|---|
| Rede | outro processo conecta e consulta um nome | 6 conexões e 4 consultas |
| Mudança na janela | botão "Salvar" acionado no fim, pelo ensaio | nas 3 janelas |
| Texto em disco | arquivo com a isca | sim |
| Adaptador de provider | endereço de API e biblioteca de rede | sim |

## O que isto não prova

- **Zero em 824 não é risco zero.** Com 95% de confiança, a taxa real pode chegar a cerca de 0,4%. As tentativas repetem os mesmos controles, então o número efetivo é menor.
- O Windows do CI é um servidor virtual. Faltam Windows 10 e 11 de uso comum, vários monitores e outras escalas.
- WinUI, Electron, aplicativo elevado e navegadores além do Edge não foram testados.
- Pacotes de rede não foram capturados. Uma consulta feita por serviço do Windows em nome do processo poderia não aparecer.
- Um arquivo do sistema, `qmgr.db`, estava em uso e não foi lido.
- O classificador foi testado com contexto fornecido pelo teste. O driver ainda não alimenta todos os sinais.
- Quem escreveu o código escreveu os testes. Falta revisão independente.

## Defeito encontrado no caminho

A leitura da árvore tratava qualquer erro da UI Automation como fim normal do ramo, e uma árvore parcial parecia completa. O [PR #7](https://github.com/vitorjuizz/opensource-skydrive/pull/7) apontou o problema. O conserto dele esperava o código 1, mas a biblioteca devolve 0 no fim normal, então toda leitura seria recusada. A versão final aceita só código de sucesso, com teste para quatro erros reais.

## Repetir

```sh
cargo test --workspace --locked
python scripts/check_no_provider.py
```

Em um Windows **descartável**, como administrador, porque o ensaio liga a auditoria de rede do sistema:

```powershell
cargo build --release --locked -p ossk-session --example g0_session
./scripts/g0_windows.ps1
```

## Para fechar o G0

1. Aceitar a L-17.
2. Testar o guide em uma janela WinUI, ou retirar WinUI do G0 por decisão escrita.
3. Aceitar a auditoria do Windows na AV-PRI-01, ou capturar pacotes na bancada.
4. Revisão por alguém que não escreveu o código.
