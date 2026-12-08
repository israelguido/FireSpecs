# Plan: FireSpecs — Botão de aprovar no painel Plans

Status: COMPLETE 2026-12-08 (T1 a T7 completos; T4 a T7 acrescentados em 2026-12-08 a pedido do usuário; T7 aprovado pela fila)
Slug: `firespecs-herdr-approve-button`

## Objetivo

Aprovar um plano direto do painel Plans do Herdr: o selo `AWAITING APPROVAL`
vira um botão que, depois de uma confirmação, manda o comando de aprovação para
um terminal. A aprovação continua explícita (é um clique do usuário, confirmado)
e fica registrada no plano como hoje.

Além do plano inteiro, cada ticket também ganha um botão de aprovar. A ordem dos
cliques define uma **fila de execução** no próprio plano, e essa fila pode ser
reordenada. Com isso o usuário escolhe a ordem em que os tickets são feitos e
pode mudá-la quando a prioridade mudar, sem editar o plano à mão.

Cada plano também ganha um botão de lixeira 🗑 que apaga o arquivo `.md` do
plano, depois de uma confirmação.

Ordem: este plano depende do fork do painel feito no T5 de
`firespecs-ticket-metrics` (`herdr/mods/firespecs-plans/`). Os tickets que mexem
no painel só começam depois dele.

O Herdr permite isso sem mudanças no app: um mod pode abrir um terminal com um
comando (`terminal.open` com `argv`) ou colar texto num terminal existente e
apertar Enter (`hc send <terminal> <texto>`).

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Comando `firespecs plan approve` (A-T1) | AC-T1.1–3 | — | agent | COMPLETE (commit e9b16eb, CI run 48140811521 verde; ver Evidência T1) |
| T2 | Botão de aprovar com confirmação no painel (A-T2) | AC-T2.1–4 | T1 | agent | COMPLETE (commit e232178, CI run 48147889404 verde; ver Evidência T2) |
| T3 | Modo "enviar ao agente" (A-T3) | AC-T3.1–3 | T2 | agent | COMPLETE (commit ec2dcf9, CI run 48153895559 verde; ver Evidência T3) |
| T4 | Aprovação por ticket e fila de execução: `firespecs ticket approve`, `move` e `unapprove` (A-T4) | AC-T4.1–5 | T1 | agent | COMPLETE (commit 867507a, CI run 48161294130 verde; ver Evidência T4) |
| T5 | Botão de aprovar por ticket e reordenação da fila no painel (A-T5) | AC-T5.1–4 | T2, T4 | agent | COMPLETE (commit 6212ee3, CI run 48165435390 verde; ver Evidência T5) |
| T6 | Comando `firespecs plan delete` (A-T6) | AC-T6.1–4 | — | agent | COMPLETE (commit d8a2e13, CI run 48166744491 verde; ver Evidência T6) |
| T7 | Botão de lixeira para apagar o plano no painel (A-T7) | AC-T7.1–4 | T2, T6 | agent | COMPLETE (commit e9ff385, CI run 48178971271 verde; ver Evidência T7) |

## T1 · `firespecs plan approve`

- **AC-T1.1**: `firespecs plan approve <arquivo>` troca a linha `Status: AWAITING APPROVAL <data>` por `Status: APPROVED <hoje> (nenhum ticket iniciado)`. Só essa linha muda; o resto do arquivo fica igual byte a byte, e a escrita é atômica. O comando não faz commit.
- **AC-T1.2**: Plano já `APPROVED` retorna 0 sem alterar nada e diz isso. Plano em outro status (`COMPLETE`, `ARCHIVED`) ou sem linha `Status:` retorna 2 com o motivo. Arquivo fora de `docs/plans/` ou que não termina em `.plan.md` retorna 2.
- **AC-T1.3**: Testes com planos temporários cobrem aprovação, plano já aprovado, status inválido, quebras de linha CRLF e arquivo inexistente.

### Evidência T1 (2026-12-08, rustc/cargo 1.98.1)

- Janela: do pedido do usuário (2026-12-08T19:18:25Z, conferido no log) ao commit `e9b16eb` (19:20:03Z).
- AC-T1.1 — ok: `src/plan.rs` (`approve_text`, `approve`). Só a primeira linha que começa com `Status:` muda, mantendo o seu final de linha; o resto do arquivo é comparado byte a byte em `approves_only_the_status_line` e `crlf_endings_are_kept`. A escrita é atômica (`fsutil::write_atomic`, agora usada também pelas métricas), e o teste confere que não sobra arquivo temporário. O comando não faz commit e avisa isso na saída. A data é a local (`date +%Y-%m-%d`), com UTC se o `date` falhar.
- AC-T1.2 — ok: plano já `APPROVED` → 0, com "already approved" e o arquivo intacto (até o horário de modificação): `already_approved_exits_0_and_changes_nothing`. `COMPLETE`, `ARCHIVED` e plano sem `Status:` → 2 com o motivo: `other_statuses_or_no_status_exit_2_unchanged`. Arquivo fora de `docs/plans/`, sem `.plan.md`, com `../` ou por link simbólico que aponta para fora → 2 sem tocar no alvo: `files_outside_docs_plans_or_without_the_suffix_exit_2` e `symlink_pointing_outside_docs_plans_exits_2`.
- AC-T1.3 — ok: 8 testes em `tests/plan.rs`, todos com planos temporários (aprovação, já aprovado, status inválido, CRLF, arquivo inexistente, caminhos recusados e a data recebida).
- No repositório real, sem alterar nada: plano `COMPLETE` → 2; plano `APPROVED` → 0, "already approved"; `README.md` → 2.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 92 passed, 0 failed; `node herdr/test/panel.test.mjs` → 7 passed.
- CI: run [48140811521](https://github.com/israelguido/FireSpecs/actions/runs/48140811521), `headSha e9b16eb668b47e85f12f9515c97e9e25ffda9f70`, `conclusion: success`, com 92 testes Rust e `7 passed` no painel.

## T2 · Botão de aprovar no painel

- **AC-T2.1**: No fork `firespecs-plans`, o selo `AWAITING APPROVAL` é clicável. O primeiro clique troca o selo por "Aprovar? ✓ ✕"; só o ✓ executa; ✕, Esc ou 5 segundos sem resposta cancelam. Selos `APPROVED` e `COMPLETE` não são clicáveis.
- **AC-T2.2** (revisado em 2026-12-08 a pedido do usuário: sem terminal): Confirmado, o painel roda `firespecs plan approve <arquivo do plano>` em segundo plano (`exec` do Herdr), na raiz do checkout do plano, sem abrir terminal nem aba. Enquanto roda, o selo mostra "Aprovando…".
- **AC-T2.3** (revisado em 2026-12-08): Depois da aprovação, o selo passa a `APPROVED` sozinho, pela releitura do painel. Se o comando falhar (ou o `firespecs` não for encontrado), o selo continua `AWAITING APPROVAL` e o cartão mostra uma linha "Não aprovado: <motivo>", que some no ✕ ou numa nova tentativa.
- **AC-T2.4** (revisado em 2026-12-08): `herdr-app check` passa. Evidência por capturas (`herdr-app shot`): selo clicável, confirmação, "Aprovando…" ou o selo `APPROVED` depois, e a linha de erro num plano que falha.

### Evidência T2 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T19:21:28Z, conferido no log) ao commit `e232178` (19:56:08Z).
- Mudança no meio do ticket: a primeira versão abria um terminal numa aba nova. Ela funcionou, mas deixava abas abertas e, na primeira tentativa, rodou um binário antigo sem `plan`. O usuário pediu que o painel só aprovasse, sem terminal, e AC-T2.2 a AC-T2.4 foram revisados. A versão final usa o `exec` do Herdr; as três abas que tinham sobrado foram fechadas.
- AC-T2.1 — ok: `statusBadge` em `herdr/mods/firespecs-plans/main.js`. Clique no selo → "Aprovar? ✓ ✕" ([2-confirmacao.png](../evidence/ticket-approve-t2/2-confirmacao.png)). O usuário confirmou no painel que esperar 5 s, Esc e ✕ cancelam sem aprovar. `APPROVED` e `COMPLETE` não são clicáveis (`approvable`), nem planos de outra máquina. Um ✓ em clique duplo ou antes de 600 ms é ignorado (`confirmArmed`).
- AC-T2.2 — ok: o ✓ roda `sh -c APPROVE_SH firespecs-approve <plano>` com `exec`, no checkout do plano. Nenhuma aba abriu: depois dos testes, `hc ls --all` não lista nenhum terminal `approve`. O caminho vai como `$1`: dois nomes com `$(…)` e aspas não executaram nada no teste.
- AC-T2.3 — ok: o plano de demonstração `zz-demo-aprovar.plan.md` passou a `Status: APPROVED 2026-12-08 (nenhum ticket iniciado)` e o selo mudou sozinho ([4-aprovado.png](../evidence/ticket-approve-t2/4-aprovado.png)). Com os binários sem permissão de execução, o selo ficou `AWAITING APPROVAL` com "Não aprovado: firespecs not found on PATH…" ([3-erro-no-cartao.png](../evidence/ticket-approve-t2/3-erro-no-cartao.png)), e o arquivo ficou intacto. O plano de demonstração foi apagado depois.
- AC-T2.4 — ok: `herdr-app check` → "check passed". Capturas: [1-selo-clicavel.png](../evidence/ticket-approve-t2/1-selo-clicavel.png) e as três acima. `node herdr/test/panel.test.mjs` → 10 passed; os testes novos cobrem quem é aprovável, o script contra o binário real (aprova, recusa `COMPLETE` com a mensagem curta, binário ausente → 127, build mais novo vence o antigo) e o `confirmArmed`.
- Comandos: `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 92 passed, 0 failed.
- CI: run [48147889404](https://github.com/israelguido/FireSpecs/actions/runs/48147889404), `headSha e232178f62d5e86e2bf6f539a1626e3aa4617bf6`, `conclusion: success`, 92 testes Rust e `10 passed` no painel.

## T3 · Modo "enviar ao agente"

- **AC-T3.1** (valores ajustados em 2026-12-08, porque o T2 deixou de abrir terminal): Uma opção do mod (`approve_target`: `background`, padrão, ou `agent`) faz o botão, em vez de aprovar em segundo plano, enviar a mensagem `aprova o plano <slug>` ao agente da space com `hc send`, para o agente aprovar, fazer commit e push seguindo o `AGENTS.md`.
- **AC-T3.2**: O agente de destino é o líder do plano (o pai dos workers ligados a ele) ou, sem líder, o único agente da space no repositório. Com zero ou mais de um candidato, o botão não envia nada e mostra o motivo no painel.
- **AC-T3.3**: Evidência por captura da mensagem chegando ao terminal do agente e do selo mudando depois. Nada é enviado sem a confirmação do AC-T2.1.

### Evidência T3 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T20:01:58Z, conferido no log) ao commit `ec2dcf9` (20:27:01Z).
- AC-T3.1 — ok: `approveMode`, `approveMessage` e `sendApproval` em `herdr/mods/firespecs-plans/main.js`. A prop `approve_target` (`background` por padrão, ou `agent`) é gravada no layout por `herdr/install.sh --approve-target`, testado numa cópia do layout: muda só essa prop e recusa outros valores com 2. Os valores mudaram de `terminal` para `background` porque o T2 deixou de abrir terminal. Depois do teste, o painel voltou a `background`.
- AC-T3.2 — ok: `pickApproveAgent` escolhe o líder do plano ou, sem líder, o único agente de nível superior da space cujo diretório fica no checkout do plano. Só contam terminais que informam status, então shells comuns ficam de fora. Com zero ou mais de um candidato, não envia e mostra o motivo; os 5 casos estão no teste "agent mode is opt-in…".
- AC-T3.3 — ok: com o modo agente ligado, o usuário confirmou no selo da demo `zz-demo-aprovar`. O cartão mostrou "Enviado a t29: …" ([1-enviado-ao-agente.png](../evidence/ticket-approve-t3/1-enviado-ao-agente.png)) e a mensagem chegou ao terminal do agente (esta sessão) às 20:26:18Z ([2-mensagem-no-terminal-do-agente.png](../evidence/ticket-approve-t3/2-mensagem-no-terminal-do-agente.png), [4-tela-inteira.png](../evidence/ticket-approve-t3/4-tela-inteira.png)). O agente rodou `firespecs plan approve` e o selo mudou ([3-aprovado-pelo-agente.png](../evidence/ticket-approve-t3/3-aprovado-pelo-agente.png)). Por ser um plano temporário, a demo não teve commit e foi apagada. O envio passa pela mesma confirmação do AC-T2.1.
- Achado no teste: uma primeira tentativa falhou porque o agente estava com uma pergunta aberta, e o `hc send` não digita num diálogo. O painel não enviou nada e mostrou o erro, que vinha como JSON cru. Agora `approveError` transforma o JSON do `hc` numa linha legível (com teste). A wiki explica esse caso.
- Comandos: `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 92 passed; `node herdr/test/panel.test.mjs` → 11 passed; `herdr-app check` → passed.
- CI: run [48153895559](https://github.com/israelguido/FireSpecs/actions/runs/48153895559), `headSha ec2dcf9dd5bfa72d8eb2afe072dbfcc5380ff973`, `conclusion: success`, 92 testes Rust e `11 passed` no painel.

## T4 · Aprovação por ticket e fila de execução

- **AC-T4.1**: `firespecs ticket approve <plano> <T#>` acrescenta o ticket ao fim de uma seção `## Fila`, que fica logo depois da tabela `## Tickets` (antes de `## Métricas`, se essa seção existir) e é criada quando não existe. Cada linha tem o formato `1. T3 — aprovado 2026-12-08`. Só a seção `## Fila` muda. A tabela de tickets e o resto do arquivo ficam iguais byte a byte, e a escrita é atômica. O comando não faz commit.
- **AC-T4.2**: Só há aprovação por ticket com o plano `APPROVED`, e só para ticket `TO-DO` ou `BLOCKED`. Ticket que já está na fila retorna 0 sem mudar nada. Plano em outro status, ticket inexistente ou ticket `IN PROGRESS`/`COMPLETE` retornam 2 com o motivo.
- **AC-T4.3**: `firespecs ticket move <plano> <T#> --to <posição>` muda a posição do ticket na fila e renumera as linhas. `firespecs ticket unapprove <plano> <T#>` tira o ticket da fila. A ordem respeita a coluna `Blocked by`: um ticket não pode ficar à frente de um bloqueador que ainda não está `COMPLETE`. Quando isso acontece, o comando retorna 2 e diz qual é o bloqueador. Para inverter uma dependência de verdade, o caminho é mudar o `Blocked by` no plano, com aprovação.
- **AC-T4.4**: O `AGENTS.md` ganha a regra da fila. Ticket na fila conta como ticket atribuído. O agente começa só o primeiro da fila cujas dependências estão `COMPLETE`, e nenhum outro. Ao começar, o ticket sai da fila e passa a `IN PROGRESS` na tabela. Sem fila, vale a atribuição por mensagem, como hoje. O painel Plans original continua lendo planos com a seção `## Fila`.
- **AC-T4.5**: Testes com planos temporários cobrem aprovar, aprovar de novo, plano não aprovado, ticket inexistente ou já iniciado, mover para cima e para baixo, mover à frente de um bloqueador (recusado), remover, CRLF e convivência com `## Métricas`.

### Evidência T4 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T21:02:18Z, conferido no log) ao commit `867507a` (21:05:53Z).
- AC-T4.1 — ok: `src/queue.rs` (`approve`, `write`). A seção `## Fila` é criada logo depois de `## Tickets`, com linhas `1. T3 — aprovado 2026-12-08`. O resto do arquivo é comparado byte a byte, a escrita é atômica (`fsutil::write_atomic`) e o comando não faz commit (avisa "not committed"). Fila vazia remove a seção e devolve o arquivo original. As Métricas, criadas antes ou depois, ficam depois da Fila (`insert_section` em `plan_metrics.rs` pula a `## Fila`).
- AC-T4.2 — ok: plano que não é `APPROVED`, ticket inexistente e ticket `IN PROGRESS` ou `COMPLETE` → 2 com o motivo. `TO-DO` e `BLOCKED` entram. Aprovar de novo → 0 e "already in the queue at position N; nothing changed".
- AC-T4.3 — ok: `move --to` renumera; posição fora da fila → 2. `unapprove` tira da fila (fora da fila → 0 sem mudança). Ninguém passa à frente de um bloqueador que não está `COMPLETE`: "T4 cannot come before T2: T4 is blocked by T2, which is TO-DO…" → 2. Detalhe necessário para manter essa regra: aprovar um bloqueador que chega depois do seu dependente o põe logo antes dele, e não no fim. O leitor da tabela agora guarda o `Blocked by` (`Ticket::blocked_by`).
- AC-T4.4 — ok: regra da fila no `AGENTS.md` (seção "Escopo e ordem de execução"). Os dois painéis leem um plano com `## Fila` igual ao mesmo plano sem ela (título, status e tickets): o fork pelo teste "a ## Fila section … does not change what the panel reads", e o `plans` original numa comparação feita numa cópia do próprio plano, com a fila gerada pelo binário ("plans (original) same tickets and status with ## Fila (7 tickets, APPROVED)").
- AC-T4.5 — ok: 11 testes em `tests/queue.rs` (aprovar, aprovar de novo, recusas, mover para cima e para baixo, passar à frente de um bloqueador, remover, CRLF, convivência com `## Métricas`, plano que termina na tabela, linha inválida na Fila e o binário de ponta a ponta).
- Comandos: `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 103 passed, 0 failed; `node herdr/test/panel.test.mjs` → 12 passed.
- CI: run [48161294130](https://github.com/israelguido/FireSpecs/actions/runs/48161294130), `headSha 867507afc65fa07ae9870b6eaad59df040e79408`, `conclusion: success`, 103 testes Rust e `12 passed` no painel.

## T5 · Botão de aprovar por ticket no painel

- **AC-T5.1**: No fork `firespecs-plans`, com o plano `APPROVED`, cada ticket `TO-DO` ou `BLOCKED` fora da fila mostra um botão "Aprovar". Ele usa a mesma confirmação do AC-T2.1 ("Aprovar T3? ✓ ✕"; ✕, Esc ou 5 segundos cancelam). Confirmado, roda `firespecs ticket approve <plano> <T#>` em segundo plano, como no AC-T2.2 revisado (sem terminal; ajuste de 2026-12-08). Tickets `IN PROGRESS` e `COMPLETE` não têm botão.
- **AC-T5.2**: Tickets na fila mostram a posição (`#1`, `#2`…) e os botões ↑, ↓ e ✕. ↑ e ↓ rodam `firespecs ticket move`. ✕ pede confirmação e roda `firespecs ticket unapprove`. A primeira posição não mostra ↑ e a última não mostra ↓.
- **AC-T5.3**: A fila e os botões se atualizam pela releitura do painel (em até 20 s, ou na hora pelo ↻). Quando o comando recusa (por exemplo, ao passar à frente de um bloqueador), a fila não muda e o cartão mostra o motivo numa linha, como no AC-T2.3 revisado.
- **AC-T5.4**: `herdr-app check` passa. Evidência por capturas (`herdr-app shot`): botão no ticket, confirmação, ticket na fila com posição, reordenação com ↑/↓ e recusa por dependência.

### Evidência T5 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T21:07:50Z, conferido no log) ao commit `6212ee3` (21:27:36Z).
- AC-T5.1 — ok: `ticketControls`, `queueable` e `confirmBox` em `herdr/mods/firespecs-plans/main.js`. Tickets `TO-DO` e `BLOCKED` fora da fila mostram "Aprovar" ([1-botao-aprovar-no-ticket.png](../evidence/ticket-approve-t5/1-botao-aprovar-no-ticket.png)), com a confirmação "Aprovar T4? ✓ ✕" ([2-confirmacao-aprovar-ticket.png](../evidence/ticket-approve-t5/2-confirmacao-aprovar-ticket.png)). ✕, Esc e 5 s cancelam e o ✓ ignora clique duplo: é o mesmo `confirmBox` do selo do plano. `IN PROGRESS`, `COMPLETE` e planos que não são `APPROVED` não têm o botão (teste "the queue is read in order…"). O comando roda em segundo plano, como no T2 revisado.
- AC-T5.2 — ok: ticket na fila mostra `#n`, ↑, ↓ e ✕ ([3-fila-com-posicoes.png](../evidence/ticket-approve-t5/3-fila-com-posicoes.png)). O primeiro não tem ↑ e o último não tem ↓ (`queueSpot`). ✕ confirma com "Tirar T4 da fila? ✓ ✕" ([5-confirmacao-tirar-da-fila.png](../evidence/ticket-approve-t5/5-confirmacao-tirar-da-fila.png)) e roda `unapprove`. Depois de reaprovado, o T4 voltou ao fim, como #3 ([6-fila-depois-de-reaprovar.png](../evidence/ticket-approve-t5/6-fila-depois-de-reaprovar.png)).
- AC-T5.3 — ok: a fila se atualiza pela releitura do plano. Recusa por dependência: no primeiro teste, um ↓ no T2 passaria o T2 para depois do T3, que depende dele. O `firespecs` recusou, a fila não mudou e o cartão mostrou o motivo, em inglês e cortado. A pedido do teste, mudou: a seta que quebraria a dependência fica apagada e só explica, em português e em linha inteira ([4-recusa-por-dependencia.png](../evidence/ticket-approve-t5/4-recusa-por-dependencia.png)). Uma recusa vinda do comando, se ainda ocorrer, é traduzida por `queueRefusal`.
- AC-T5.4 — ok: `herdr-app check` → passed. Capturas 1 a 6 acima, de um plano de demonstração (`zz-demo-fila`) apagado depois, sem commit. O usuário confirmou no painel cada passo: aprovar T3, T2 e T4 (o T2 entrou antes do T3), subir e descer, seta apagada, tirar e reaprovar.
- Testes: `node herdr/test/panel.test.mjs` → 14 passed, incluindo os botões rodando `firespecs ticket approve`, `move` e `unapprove` contra o binário real, com a recusa por dependência. `cargo fmt --check`, `clippy -D warnings` → 0; `cargo test` → 103 passed.
- CI: run [48165435390](https://github.com/israelguido/FireSpecs/actions/runs/48165435390), `headSha 6212ee3ea899bffd0c20a137beba6a364588f0d9`, `conclusion: success`, 103 testes Rust e `14 passed` no painel.

## T6 · `firespecs plan delete`

- **AC-T6.1**: `firespecs plan delete <arquivo>` apaga o arquivo do plano da árvore de trabalho. Não faz commit nem push: o resto do fluxo segue o `AGENTS.md`. Só aceita arquivo em `docs/plans/` terminado em `.plan.md`; qualquer outro caminho, inclusive link simbólico que aponte para fora, retorna 2 e não apaga nada.
- **AC-T6.2**: O comando recusa, com 2 e o motivo, quando apagar não teria volta pelo git: arquivo nunca commitado ou com mudanças não commitadas. Também recusa quando algum ticket está `IN PROGRESS`. `--force` passa por cima dessas recusas, mas só pelo terminal: o painel nunca o usa.
- **AC-T6.3**: Antes de apagar, o comando lista os arquivos do repositório que citam o slug ou o nome do plano (outros planos, `docs/wiki/`, `README.md`). Isso é só aviso: não impede a exclusão. A saída também diz que o plano só some do painel depois que a exclusão chegar ao `origin/HEAD`, porque o painel também lê os planos de lá. Depois de apagar, mostra o commit de onde o arquivo pode ser recuperado (`git restore --source <commit>`).
- **AC-T6.4**: Testes com repositórios git temporários cobrem exclusão normal, plano fora de `docs/plans/`, link simbólico, arquivo não commitado, arquivo alterado, ticket `IN PROGRESS`, `--force` e a lista de citações.

### Evidência T6 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T21:32:48Z, conferido no log) ao commit `d8a2e13` (21:34:30Z). Antes de começar, o T6 saiu da fila com `firespecs ticket unapprove`, conforme a regra da fila no `AGENTS.md`. O usuário tinha posto T6 e T7 na fila pelo painel.
- AC-T6.1 — ok: `delete` e `run_delete` em `src/plan.rs`. Apaga só da árvore de trabalho; o teste confere `git status` = `D docs/plans/demo.plan.md`, sem commit. Caminhos fora de `docs/plans/`, sem `.plan.md`, com `../` ou inexistentes → 2. Links simbólicos → 2, inclusive com `--force` e mesmo quando apontam para dentro, para nunca apagar o alvo de um link (`paths_outside_docs_plans_and_symlinks_exit_2_and_delete_nothing`).
- AC-T6.2 — ok: recusa com 2 e o motivo quando o arquivo nunca foi commitado, tem mudanças não commitadas ou está fora de um repositório git, e quando há ticket `IN PROGRESS`. A mensagem diz como fazer pelo terminal (`--force`). `--force` passa por cima e avisa quando o git não tem cópia ("cannot be undone"). O painel nunca usará `--force` (T7). No repositório real, o próprio plano deste ticket foi recusado pelos dois motivos ("uncommitted changes" e "ticket T6 is IN PROGRESS"), e o arquivo ficou intacto.
- AC-T6.3 — ok: lista os arquivos rastreados que citam o slug ou o nome do arquivo (`git grep -F`), sem bloquear a exclusão (`lists_the_files_that_mention_the_plan`). Avisa que o painel também lê o `origin/HEAD` e mostra `git restore --source <commit> -- <arquivo>`, que o teste executa e com o qual recupera o conteúdo idêntico.
- AC-T6.4 — ok: 7 testes em `tests/plan_delete.rs` com repositórios git temporários: exclusão normal com restauração, lista de citações, caminhos e links recusados, não commitado, alterado, `IN PROGRESS`, `--force` e fora de repositório.
- Comandos: `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 110 passed, 0 failed; `node herdr/test/panel.test.mjs` → 14 passed.
- CI: run [48166744491](https://github.com/israelguido/FireSpecs/actions/runs/48166744491), `headSha d8a2e1393d4bae5aaf50c676495bd88831f767ea`, `conclusion: success`, 110 testes Rust e `14 passed` no painel.

## T7 · Botão de lixeira no painel

- **AC-T7.1**: No fork `firespecs-plans`, cada plano mostra um ícone de lixeira 🗑 discreto, longe dos botões de aprovar, para evitar clique por engano. O primeiro clique troca o ícone por "Apagar <slug>? ✓ ✕"; só o ✓ executa; ✕, Esc ou 5 segundos cancelam.
- **AC-T7.2** (revisado em 2026-12-08 a pedido do usuário: em segundo plano, sem terminal): Confirmado, o painel roda `firespecs plan delete <arquivo>` em segundo plano, como no AC-T2.2 revisado, sem `--force`. Quando o comando recusa, nada é apagado e o cartão mostra o motivo e o comando com `--force` para rodar no terminal, se o usuário quiser mesmo.
- **AC-T7.3**: Depois da exclusão, o painel marca o plano como "apagado localmente" até a exclusão chegar ao `origin/HEAD`, em vez de mostrá-lo como se nada tivesse acontecido.
- **AC-T7.4** (revisado em 2026-12-08): `herdr-app check` passa. Evidência por capturas (`herdr-app shot`): ícone, confirmação, recusa de plano não commitado no cartão e plano marcado como apagado.

### Evidência T7 (2026-12-08)

- Janela: do pedido do usuário (2026-12-08T22:05:40Z, conferido no log) ao commit `e9ff385` (22:40:53Z). O T7 saiu da fila com `firespecs ticket unapprove` antes de começar, e a fila, vazia, saiu do plano.
- AC-T7.1 — ok: `trashButton` em `herdr/mods/firespecs-plans/main.js`, com ícone próprio (`trash.svg`, no traço dos ícones do Herdr), apagado, no fim da segunda linha do cartão, abaixo do ↗ e longe do selo ([1-lixeira-nos-planos.png](../evidence/ticket-approve-t7/1-lixeira-nos-planos.png)). O clique mostra "Apagar demo-commitado? ✓ ✕" ([2-confirmacao-apagar.png](../evidence/ticket-approve-t7/2-confirmacao-apagar.png)), no mesmo `confirmBox` do T2 (✕, Esc e 5 s cancelam; ✓ ignora clique duplo).
- AC-T7.2 — ok (revisado: segundo plano, sem terminal): `runDelete` roda `deleteArgv` = `firespecs plan delete <arquivo>`, nunca com `--force` (teste "the trash button runs firespecs plan delete without --force"). Um plano com mudanças não commitadas foi recusado e ficou intacto; o cartão mostrou "Não apagado: tem mudanças não commitadas… rode no terminal: firespecs plan delete --force docs/plans/demo-alterado.plan.md" ([3-recusa-plano-alterado.png](../evidence/ticket-approve-t7/3-recusa-plano-alterado.png)).
- AC-T7.3 — ok: o plano commitado foi apagado da árvore de trabalho (`git status`: `D docs/plans/demo-commitado.plan.md`). Como ainda estava no `origin/HEAD`, o painel mostrou "APAGADO LOCALMENTE" e "some do painel quando a exclusão chegar ao origin (push)", sem lixeira e sem botões ([4-apagado-localmente.png](../evidence/ticket-approve-t7/4-apagado-localmente.png)). Depois do commit e do push no repositório de demonstração, o plano saiu do painel ([5-some-depois-do-push.png](../evidence/ticket-approve-t7/5-some-depois-do-push.png)). A marca fica guardada no painel e é descartada quando o plano some ou o arquivo volta (`pruneDeleted`, com teste).
- AC-T7.4 — ok: `herdr-app check` → passed; capturas 1 a 5 acima. O teste usou um repositório de demonstração no scratchpad, com `origin` próprio e uma aba temporária na space do FireSpecs, para não fazer push de planos falsos no repositório real. Aba e repositório foram removidos depois. O usuário confirmou no painel a recusa e a exclusão.
- Comandos: `node herdr/test/panel.test.mjs` → 16 passed; `cargo fmt --check` e `clippy -D warnings` → 0; `cargo test` → 110 passed.
- CI: run [48178971271](https://github.com/israelguido/FireSpecs/actions/runs/48178971271), `headSha e9ff385ffecb8dd6960138f0a8706e4c1def3fe1`, `conclusion: success`, 110 testes Rust e `16 passed` no painel.

## Como usar o progresso

- O plano começa em **0/7**. T1 e T6 podem começar logo após a aprovação, e T4 depois do T1. T2, T3, T5 e T7 dependem do fork do painel (T5 de `firespecs-ticket-metrics`).
- Tickets com código Rust só fecham com `cargo check --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passando e o CI verde no commit do ticket.

## Fora deste plano

Iniciar tickets pelo painel (aprovar põe o ticket na fila; quem começa é o
agente, seguindo o `AGENTS.md`), enviar a aprovação de ticket ao agente com
`hc send` (pode virar uma extensão do T3), rejeitar ou arquivar planos (apagar
está no T6 e no T7), apagar pelo painel com `--force`, fazer commit ou push da
exclusão e
qualquer ação no Maestri ou no Orca.

## Referências

- `docs/plans/firespecs-ticket-metrics.plan.md`: T5 cria o fork `herdr/mods/firespecs-plans/`.
- `AGENTS.md`: aprovação explícita e regras de status; o T4 acrescenta a regra da fila.
- `docs/plans/firespecs-phase-2-execution-loop.plan.md`: o `firespecs run` da Fase 2 pode passar a ler a `## Fila` para escolher o ticket; isso fica para um ajuste daquele plano.
