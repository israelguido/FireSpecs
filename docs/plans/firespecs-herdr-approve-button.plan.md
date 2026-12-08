# Plan: FireSpecs — Botão de aprovar no painel Plans

Status: APPROVED 2026-12-08 (nenhum ticket iniciado)
Slug: `firespecs-herdr-approve-button`

## Objetivo

Aprovar um plano direto do painel Plans do Herdr: o selo `AWAITING APPROVAL`
vira um botão que, depois de uma confirmação, manda o comando de aprovação para
um terminal. A aprovação continua explícita (é um clique do usuário, confirmado)
e fica registrada no plano como hoje.

Ordem: este plano depende do fork do painel feito no T5 de
`firespecs-ticket-metrics` (`herdr/mods/firespecs-plans/`). Os tickets que mexem
no painel só começam depois dele.

O Herdr permite isso sem mudanças no app: um mod pode abrir um terminal com um
comando (`terminal.open` com `argv`) ou colar texto num terminal existente e
apertar Enter (`hc send <terminal> <texto>`).

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Comando `firespecs plan approve` (A-T1) | AC-T1.1–3 | — | agent | TO-DO |
| T2 | Botão de aprovar com confirmação no painel (A-T2) | AC-T2.1–4 | T1 | agent | TO-DO |
| T3 | Modo "enviar ao agente" (A-T3) | AC-T3.1–3 | T2 | agent | TO-DO |

## T1 · `firespecs plan approve`

- **AC-T1.1**: `firespecs plan approve <arquivo>` troca a linha `Status: AWAITING APPROVAL <data>` por `Status: APPROVED <hoje> (nenhum ticket iniciado)`. Só essa linha muda; o resto do arquivo fica igual byte a byte, e a escrita é atômica. O comando não faz commit.
- **AC-T1.2**: Plano já `APPROVED` retorna 0 sem alterar nada e diz isso. Plano em outro status (`COMPLETE`, `ARCHIVED`) ou sem linha `Status:` retorna 2 com o motivo. Arquivo fora de `docs/plans/` ou que não termina em `.plan.md` retorna 2.
- **AC-T1.3**: Testes com planos temporários cobrem aprovação, plano já aprovado, status inválido, quebras de linha CRLF e arquivo inexistente.

## T2 · Botão de aprovar no painel

- **AC-T2.1**: No fork `firespecs-plans`, o selo `AWAITING APPROVAL` é clicável. O primeiro clique troca o selo por "Aprovar? ✓ ✕"; só o ✓ executa; ✕, Esc ou 5 segundos sem resposta cancelam. Selos `APPROVED` e `COMPLETE` não são clicáveis.
- **AC-T2.2**: Confirmado, o painel abre um terminal numa aba nova da space, rodando `firespecs plan approve <arquivo do plano>` na raiz do repositório. O terminal fica aberto com a saída do comando, para o usuário ver o resultado.
- **AC-T2.3**: Depois da aprovação, o selo passa a `APPROVED` sozinho, pela releitura do painel (em até 20 s, ou na hora pelo ↻). Se o comando falhar, o selo continua `AWAITING APPROVAL` e a saída do terminal mostra o erro.
- **AC-T2.4**: `herdr-app check` passa. Evidência por capturas (`herdr-app shot`): selo clicável, confirmação, terminal com a saída e selo `APPROVED` depois.

## T3 · Modo "enviar ao agente"

- **AC-T3.1**: Uma opção do mod (`approve_target`: `terminal`, padrão, ou `agent`) faz o botão, em vez de abrir um terminal, enviar a mensagem `aprova o plano <slug>` ao agente da space com `hc send`, para o agente aprovar, fazer commit e push seguindo o `AGENTS.md`.
- **AC-T3.2**: O agente de destino é o líder do plano (o pai dos workers ligados a ele) ou, sem líder, o único agente da space no repositório. Com zero ou mais de um candidato, o botão não envia nada e mostra o motivo no painel.
- **AC-T3.3**: Evidência por captura da mensagem chegando ao terminal do agente e do selo mudando depois. Nada é enviado sem a confirmação do AC-T2.1.

## Como usar o progresso

- O plano começa em **0/3**. T1 pode começar logo após a aprovação; T2 e T3 dependem do fork do painel (T5 de `firespecs-ticket-metrics`).
- Tickets com código Rust só fecham com `cargo check --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passando e o CI verde no commit do ticket.

## Fora deste plano

Aprovar tickets individuais pelo painel, iniciar tickets pelo painel, rejeitar ou
arquivar planos e qualquer ação no Maestri ou no Orca.

## Referências

- `docs/plans/firespecs-ticket-metrics.plan.md`: T5 cria o fork `herdr/mods/firespecs-plans/`.
- `AGENTS.md`: aprovação explícita e regras de status.
