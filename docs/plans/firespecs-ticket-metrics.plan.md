# Plan: FireSpecs — Métricas por ticket

Status: COMPLETE 2026-12-08
Slug: `firespecs-ticket-metrics`

## Objetivo

Mostrar, ao lado de cada ticket, quanto ele custou: tempo (horas, minutos e
segundos), tokens e estimativa de gasto em dólares, além do commit que o entregou.
As métricas ficam no próprio plano, numa seção `## Métricas`, e aparecem no painel
Plans do Herdr com uma seta para recolher ou expandir.

Este plano vem **antes da Fase 2** (`firespecs-phase-2-execution-loop`): nenhum
ticket da Fase 2 começa antes de este plano estar completo, e a Fase 2 passa a
gravar as métricas de cada execução com os módulos entregues aqui.

Os tokens vêm dos logs de sessão do Claude Code (`<config>/projects/*/*.jsonl`),
que registram por mensagem o modelo, o horário, o `cwd` e o uso (entrada, saída,
escrita e leitura de cache). Assim as métricas funcionam já agora, sem `firespecs run`.

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Seção `## Métricas` no plano: leitura e escrita (M-T1) | AC-T1.1–3 | — | agent | COMPLETE (commit 183c0b4, CI run 48127422454 verde; ver Evidência T1) |
| T2 | Coleta de tokens dos logs do Claude Code (M-T2) | AC-T2.1–4 | — | agent | COMPLETE (commit bec59c2, CI run 48129255562 verde; ver Evidência T2) |
| T3 | Tabela de preços e estimativa em USD (M-T3) | AC-T3.1–3 | T2 | agent | COMPLETE (commit 9e6a63d, CI run 48131287199 verde; ver Evidência T3) |
| T4 | Comandos `firespecs metrics` (M-T4) | AC-T4.1–4 | T1, T2, T3 | agent | COMPLETE (commit 34645e6, CI run 48132944693 verde; ver Evidência T4) |
| T5 | Métricas no painel Plans com seta para recolher (M-T5) | AC-T5.1–4 | T1 | agent | COMPLETE (commit 36dc75c, CI run 48137765557 verde; ver Evidência T5) |
| T6 | Métricas da Fase 1 como demonstração (M-T6) | AC-T6.1–2 | T4, T5 | agent | COMPLETE (commit 5ce246a, CI run 48139262143 verde; ver Evidência T6) |

## Métricas

| # | Tempo | Tokens | Custo (USD) | Commit |
| --- | --- | --- | --- | --- |
| T1 | 0h 10m 34s | 5.012.283 | ~$2.01 | 183c0b4 |
| T2 | 0h 05m 15s | 3.241.222 | ~$1.20 | bec59c2 |
| T3 | 0h 04m 21s | 3.392.906 | ~$2.44 | 9e6a63d |
| T4 | 0h 04m 14s | 2.679.636 | ~$1.40 | 34645e6 |
| T5 | 0h 21m 04s | 15.815.995 | ~$4.85 | 36dc75c |

## T1 · Seção `## Métricas` no plano

- **AC-T1.1**: O formato é uma tabela numa seção `## Métricas`, depois de `## Tickets`, com as colunas `#`, `Tempo`, `Tokens`, `Custo (USD)` e `Commit`. Exemplo de linha: `| T1 | 1h 02m 03s | 1.234.567 | ~$3.40 | a1b2c3d |`. Tempo sempre em `Xh MMm SSs`; tokens com separador de milhar; custo com `~` por ser estimativa; commit com 7 caracteres.
- **AC-T1.2**: A biblioteca lê e grava a seção. Gravar a linha de um ticket cria a seção se ela não existir, substitui só aquela linha e deixa o resto do arquivo igual byte a byte, inclusive a tabela de tickets e os finais de linha. A escrita é atômica (arquivo temporário e `rename`).
- **AC-T1.3**: Fixtures cobrem plano sem seção, com seção, com linha de ticket inexistente e com valores malformados; inválidos retornam 2 com arquivo e linha. O painel Plans atual continua lendo os planos com a seção nova.

### Evidência T1 (2026-12-08, rustc/cargo 1.98.1)

- Período de trabalho: 2026-12-08T18:03:09Z a 2026-12-08T18:05:18Z (para o T6 calcular as métricas deste ticket).
- AC-T1.1 — ok: `src/plan_metrics.rs` define a seção `## Métricas` com as colunas `#`, `Tempo`, `Tokens`, `Custo (USD)` e `Commit`. `values_format_as_specified` confere `1h 02m 03s`, `1.234.567`, `~$3.40`, `?` e o commit com 7 caracteres.
- AC-T1.2 — ok: `upsert_creates_section_after_tickets_and_keeps_the_rest`, `upsert_replaces_only_the_ticket_row`, `upsert_inserts_new_row_in_ticket_order`, `upsert_preserves_crlf_and_trailing_bytes` e `upsert_at_end_of_file_without_trailing_newline` comparam o arquivo inteiro antes e depois. `write_file_is_atomic_and_leaves_no_temp_file` e `write_file_with_invalid_plan_changes_nothing` cobrem a escrita atômica.
- AC-T1.3 — ok: fixtures em `tests/fixtures/plans/` (`no_metrics`, `with_metrics`, `unknown_ticket`, `malformed_metrics`) e `other_malformed_cases` (tempo, tokens, custo, commit, células, duplicado e colunas). Inválidos → `Error::Usage`/exit 2 com arquivo e linha (ex.: `malformed_metrics.plan.md:15: invalid Tempo … 62 minutes`). `repository_plans_read_without_error` lê todos os planos de `docs/plans/`. Painel: a função `parsePlan` do mod Plans instalado, rodada no Node, lê `with_metrics.plan.md` e `no_metrics.plan.md` com os mesmos tickets e estados.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 43 passed, 0 failed (cli 6, config 7, doctor 9, init 5, plan_metrics 16).
- CI: run [48127422454](https://github.com/israelguido/FireSpecs/actions/runs/48127422454), `headSha 183c0b4815d330267b0f0c0059a97a8e0e4c8649`, `conclusion: success`, mesmos 43 testes no log.

## T2 · Coleta de tokens dos logs do Claude Code

- **AC-T2.1**: O coletor lê os logs de sessão do diretório de configuração do Claude Code: `CLAUDE_CONFIG_DIR` quando definido, senão `~/.claude`, mais diretórios extras em `[metrics] claude_dirs` no `firespecs.toml` (por exemplo, `~/.claude-pessoal`). Inclui os logs de subagentes.
- **AC-T2.2**: Entram só as mensagens dentro da janela `[início, fim]` e cujo `cwd` está no repositório ou numa de suas worktrees. Mensagens repetidas com o mesmo `message.id` contam uma vez. O resultado soma, por modelo, tokens de entrada, saída, escrita de cache (5 min e 1 h) e leitura de cache.
- **AC-T2.3**: O coletor só lê. Nenhum conteúdo de mensagem (prompts, respostas, saídas de ferramentas) é copiado para o plano, para o banco ou para a saída; só contagens, modelos e horários.
- **AC-T2.4**: Os testes usam logs sintéticos em diretórios temporários e cobrem: janela, `cwd` de outro projeto, worktree do mesmo repositório, mensagem duplicada, vários modelos, subagente e linha JSON inválida (ignorada e contada num aviso). Nenhum teste lê os logs reais do usuário.

### Evidência T2 (2026-12-08, rustc/cargo 1.98.1)

- Período de trabalho: 2026-12-08T18:17:30Z a 2026-12-08T18:19:25Z (para o T6).
- Formato confirmado nos logs reais desta máquina (só contagens): entradas `assistant` com `timestamp`, `cwd` e `message.{id, model, usage}`; subagentes em `<sessão>/subagents/agent-*.jsonl`. Cada mensagem aparece em média duas vezes (321 entradas para 152 ids), sempre com o mesmo uso; sem deduplicação os tokens dobrariam.
- AC-T2.1 — ok: `usage::claude_dirs` usa `CLAUDE_CONFIG_DIR` ou `~/.claude` e acrescenta `[metrics] claude_dirs` (com `~` expandido, sem duplicatas); testes `claude_dirs_from_env_home_and_config` e `metrics_section_parses_in_firespecs_toml`. Subagentes: `subagent_logs_are_included`.
- AC-T2.2 — ok: `window_bounds_are_inclusive_and_outside_is_ignored`, `other_project_cwd_is_ignored_and_subfolders_count` (inclui `repo-other`, que não conta), `duplicated_message_ids_count_once`, `models_are_summed_separately_with_every_token_kind`, `cache_write_without_split_counts_as_5m` e `worktrees_of_the_same_repo_count` (worktree real via `git worktree add`).
- AC-T2.3 — ok: as structs de leitura não têm campo de conteúdo; `nothing_from_message_content_is_kept` coloca um texto de prompt no log e confere que ele não aparece no resultado.
- AC-T2.4 — ok: 14 testes em `tests/usage.rs`, todos com logs sintéticos em diretórios temporários; `invalid_json_lines_are_skipped_and_counted` cobre JSON inválido. Valores de epoch conferidos com `date -u` (`2026-12-08T15:38:34Z` → 1796744314).
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 57 passed, 0 failed (cli 6, config 7, doctor 9, init 5, plan_metrics 16, usage 14).
- CI: run [48129255562](https://github.com/israelguido/FireSpecs/actions/runs/48129255562), `headSha bec59c269b3b7cb9b044244608d9d497b7986426`, `conclusion: success`, mesmos 57 testes no log.

## T3 · Preços e estimativa em USD

- **AC-T3.1**: O `firespecs.toml` aceita `[pricing."<modelo>"]` com preços em USD por milhão de tokens para entrada, saída, escrita de cache 5 min, escrita de cache 1 h e leitura de cache. Os valores padrão vêm da página oficial de preços, conferida na data da implementação; a data e o link ficam registrados no código e na evidência.
- **AC-T3.2**: O custo é a soma por modelo de tokens × preço. Modelo sem preço gera custo `?` e um aviso com o nome do modelo, sem derrubar o comando. A saída e o plano chamam o valor de estimativa (`~$`), porque planos por assinatura não cobram por token.
- **AC-T3.3**: Testes cobrem um modelo, vários modelos, cache 5 min e 1 h, modelo sem preço e arredondamento para centavos.

### Evidência T3 (2026-12-08, rustc/cargo 1.98.1)

- Período de trabalho: 2026-12-08T18:28:29Z a 2026-12-08T18:31:45Z (para o T6).
- Fonte dos preços: página oficial <https://platform.claude.com/docs/en/about-claude/pricing>, conferida em 2026-12-08. Data e link estão em `src/pricing.rs` (`PRICING_CHECKED`, `PRICING_SOURCE`). Exemplo: Claude Opus 5.5 custa $4 de entrada, $20 de saída, $5 de escrita 5 min, $8 de escrita 1 h e $0,20 de leitura por milhão.
- AC-T3.1 — ok: `[pricing."<modelo>"]` (`config::ModelPrice`, com os cinco preços obrigatórios e `deny_unknown_fields`) substitui o preço embutido do modelo ou acrescenta um modelo novo. Os preços ficam em micro-dólares inteiros (`config::Price`), então a conta é exata. Testes: `config_pricing_overrides_and_adds_models`, `config_pricing_rejects_bad_tables` (campo faltando, campo desconhecido, preço negativo, texto) e `built_in_prices_match_the_official_page`. A tabela embutida tem 17 modelos atuais. Um nome com data (`claude-haiku-4-5-20251001`) cai no nome sem data.
- AC-T3.2 — ok: `pricing::estimate` soma, por modelo, tokens × preço de cada tipo e arredonda para o centavo uma única vez, no total. Modelo com tokens e sem preço → `Cost::Unknown` (`?`), e `Estimate::warnings()` dá uma linha por modelo, com nome e a tabela a acrescentar. Nada falha; a impressão do aviso entra no comando do T4. Modelo sem tokens (`<synthetic>`) não exige preço. O valor sai como `~$`.
- Limites da estimativa, documentados em `src/pricing.rs`: não aplica fast mode, inferência só nos EUA, Batch API nem o preço maior do Haiku 5.5 para prompts acima de 100 mil tokens. Planos por assinatura não cobram por token.
- AC-T3.3 — ok: 13 testes em `tests/pricing.rs`: um modelo, vários modelos, cache 5 min, 1 h e leitura, modelo sem preço, arredondamento (1.249 tokens → 0¢, 1.250 → 1¢, arredondamento no total e não por parte) e contagens grandes sem overflow.
- Conferência com dados reais (só contagens, sem gravar nada): na janela do T2, o resultado foi `claude-opus-5-5`, com 16 de entrada, 15.906 de saída, 16.795 de escrita 1 h e 2.004.044 de leitura, ~$0.85. A conta à mão bate: 0,31812 + 0,13436 + 0,40081 + 0,00006 = 0,85335.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 70 passed, 0 failed (cli 6, config 7, doctor 9, init 5, plan_metrics 16, pricing 13, usage 14).
- CI: run [48131287199](https://github.com/israelguido/FireSpecs/actions/runs/48131287199), `headSha 9e6a63db98f9a7257f441b9de46ab8275fcb73e6`, `conclusion: success`, mesmos 70 testes no log.

## T4 · Comandos `firespecs metrics`

- **AC-T4.1**: `firespecs metrics start T<n>` registra o início do ticket em `.firespecs/metrics.json` (o diretório recebe um `.gitignore` próprio com `*`). `firespecs metrics stop T<n>` fecha a janela, coleta tokens e custo, pega o commit de `HEAD` (ou `--commit <hash>`) e grava a linha do ticket na seção `## Métricas`.
- **AC-T4.2**: `firespecs metrics record T<n> --from <ISO> --to <ISO> [--commit <hash>]` grava métricas de uma janela informada, para tickets já concluídos. `firespecs metrics show [--plan]` imprime a tabela com o total do plano.
- **AC-T4.3**: O plano vem de `--plan <arquivo>`. Sem a opção, usa o plano `APPROVED` em `docs/plans/` que tem um ticket `IN PROGRESS`; se não houver exatamente um, retorna 2 e lista os candidatos (mesma regra do AC-T1.2 da Fase 2). `stop` sem `start` correspondente retorna 3 e sugere `record`.
- **AC-T4.4**: Testes de ponta a ponta com repositório temporário, logs sintéticos e preços de teste cobrem `start`/`stop`, `record`, `show` e os erros. O tempo é medido pelo relógio do sistema e mostrado como `Xh MMm SSs`.

### Evidência T4 (2026-12-08, rustc/cargo 1.98.1)

- Período de trabalho: 2026-12-08T18:36:55Z a 2026-12-08T18:40:04Z (para o T6).
- AC-T4.1 — ok: `firespecs metrics start T<n>` grava `{plano, ticket, início}` em `.firespecs/metrics.json` e cria `.firespecs/.gitignore` com `*`. `stop` fecha a janela, coleta os tokens (T2), estima o custo (T3), pega o commit de `HEAD` ou de `--commit` e grava a linha (T1). A janela só sai do estado depois que a linha foi gravada. Teste `start_then_stop_writes_the_row_with_time_tokens_cost_and_commit`: janela de 1h 02m 03s; mensagens antes e depois da janela e uma duplicada ficam de fora; resultado `| T2 | 1h 02m 03s | 1.500.000 | ~$2.00 | <HEAD> |`; `git status` limpo. Também `starting_twice_keeps_the_first_start`.
- AC-T4.2 — ok: `record` com `--from`/`--to` (e `--commit` opcional; sem ele, usa `HEAD`) em `record_writes_a_past_window_with_the_given_commit` e `record_defaults_to_head_and_rejects_bad_windows`. `show` imprime a tabela com uma linha `Total` (tempo, tokens e custo somados; custo `?` se alguma linha for `?`) e avisa que o custo é estimativa: `show_prints_rows_and_the_plan_total` e `show_total_is_unknown_when_any_cost_is_unknown`.
- AC-T4.3 — ok: sem `--plan`, só entra plano `APPROVED` com ticket `IN PROGRESS`. Com zero ou mais de um, retorna 2 e lista os planos (com os tickets em andamento): `without_plan_option_zero_or_several_candidates_exit_2_with_the_list`. `stop` sem `start` retorna 3 e sugere `firespecs metrics record`: `stop_without_start_exits_3_and_suggests_record`. Outros erros: ticket inválido ou fora da tabela → 2; sem commit `HEAD` e sem `--commit` → 3; config inválida → 2; modelo sem preço → custo `?` com aviso e código 0.
- AC-T4.4 — ok: 14 testes em `tests/metrics.rs` com repositório git temporário, logs sintéticos e preços de teste (`CLAUDE_CONFIG_DIR` e `HOME` apontam para o diretório temporário; nenhum log real é lido). O tempo vem do relógio do sistema (`binary_start_and_stop_use_the_system_clock` roda o binário de verdade), sempre em `Xh MMm SSs`. `timestamps_format_back_to_rfc3339_utc` cobre o novo `usage::format_timestamp`.
- Conferência no repositório real, só leitura: `firespecs metrics show` escolheu sozinho `docs/plans/firespecs-ticket-metrics.plan.md`, o único `APPROVED` com ticket `IN PROGRESS`, e respondeu `no ## Métricas section yet`, código 0, sem gravar nada.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 84 passed, 0 failed (cli 6, config 7, doctor 9, init 5, metrics 14, plan_metrics 16, pricing 13, usage 14).
- CI: run [48132944693](https://github.com/israelguido/FireSpecs/actions/runs/48132944693), `headSha 34645e6f5a46c7a6847e33201e1492d439e555dc`, `conclusion: success`, mesmos 84 testes no log.

## T5 · Métricas no painel Plans

- **AC-T5.1**: O mod do painel vira um fork versionado neste repositório, em `herdr/mods/firespecs-plans/`, com um script `herdr/install.sh` que copia o mod para `~/.config/herdr-app/mods/` e troca o mod `plans` pelo `firespecs-plans` no layout `mine-plans`. `herdr-app check` passa.
- **AC-T5.2**: Cada ticket com métricas ganha uma seta (▸/▾) ao lado do ID. Expandido, mostra uma linha com tempo, tokens, custo e commit. O cabeçalho do cartão mostra o total do plano (tempo, tokens, custo) e uma seta que recolhe ou expande as métricas de todos os tickets de uma vez.
- **AC-T5.3**: O estado aberto/fechado de cada plano e ticket persiste entre recargas do Herdr. Por padrão, as métricas aparecem expandidas. Tickets sem métricas não mostram seta.
- **AC-T5.4**: Evidência por capturas (`herdr-app shot`) do painel com métricas expandidas, recolhidas por ticket e recolhidas no plano inteiro, e depois de recarregar o Herdr.

### Evidência T5 (2026-12-08, herdr-app, Node v24)

- Período de trabalho: 2026-12-08T18:44:27Z a 2026-12-08T19:04:41Z (para o T6).
- Origem: o mod `plans` de `FBisca/herdr-app-mods` não tem licença declarada. O usuário informou em 2026-12-08 que é dono daquele repositório e autorizou o fork. O cabeçalho de `main.js` registra a origem.
- AC-T5.1 — ok: o fork está em `herdr/mods/firespecs-plans/` (`main.js`, `mod.json`, `jsconfig.json`, `plans.svg`). Do original, só uma linha mudou (o recuo do detalhe); o resto é adição. `herdr/install.sh` copia o mod para `~/.config/herdr-app/mods/`, troca `"mod": "plans"` por `"mod": "firespecs-plans"` no layout `mine-plans` (com cópia em `mine-plans.json.bak-firespecs`) e roda `herdr-app check`. Teste numa cópia temporária: instalou, trocou o layout e, rodado de novo, manteve o layout. Instalado nesta máquina, `herdr-app check` → `check passed`. O aviso `a reload stranded script tasks` também aparece no mod original e vem do próprio `check`.
- AC-T5.2 — ok: tickets com métricas ganham um botão ▸/▾ ao lado do ID, e expandidos mostram tempo, tokens e custo em pílulas, com o commit em seguida. O cabeçalho do cartão mostra o **Total** do plano em pílulas e um botão que recolhe tudo (quando há algo aberto) ou mostra tudo. Por pedido do usuário durante o ticket: pílulas sem o ícone de relógio e tempo e tokens arredondados no painel (`2m`, `1h 02m`, `850k`, `1,2M`). O plano continua com os valores exatos.
- AC-T5.3 — ok: o estado é salvo por plano e por ticket no `localStorage` do mod (`~/.config/herdr-app/data/firespecs-plans/store-*.json`). Começa aberto, e tickets sem métricas não têm botão. O arquivo gravado bateu com a tela em cada passo. Depois de reinstalar e recarregar o layout, o estado voltou igual. Não reiniciei o app inteiro, a pedido do usuário; o estado fica no arquivo em disco.
- AC-T5.4 — ok: capturas (`herdr-app shot`, recortadas no painel) de um plano de demonstração temporário, já apagado, em `docs/evidence/ticket-metrics-t5/`: `1-expandido.png`, `2-recolhido-por-ticket.png`, `3-recolhido-no-plano.png` e `4-depois-de-recarregar.png`. Os cliques foram feitos pelo usuário, porque o Herdr não tem comando de clique.
- Ajuste durante os testes: com a seta pequena, um clique caiu na linha do ticket e abriu o detalhe em vez das métricas. A seta virou um botão de 20×18 px com fundo, e os cliques seguintes funcionaram.
- Testes da lógica do painel: `node herdr/test/panel.test.mjs` → 7 passed (leitura, CRLF, total, linhas malformadas, arredondamento, setas com persistência, planos do repositório). Roda também no CI.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 84 passed, 0 failed; `node herdr/test/panel.test.mjs` → 7 passed; `herdr-app check herdr/mods/firespecs-plans` → passed; `sh -n herdr/install.sh` → 0.
- CI: run [48137765557](https://github.com/israelguido/FireSpecs/actions/runs/48137765557), `headSha 36dc75caad0d09b34e8d1e3dc3b57b91559ab076`, `conclusion: success`, com 84 testes Rust e `7 passed` no passo do painel (Node v24.22.3).

## T6 · Métricas da Fase 1

- **AC-T6.1**: Com `firespecs metrics record`, os tickets T1 a T4 da Fase 1 ganham métricas a partir dos logs reais desta máquina. As janelas vêm dos horários dos pedidos e dos commits de cada ticket, e o plano registra como cada janela foi definida.
- **AC-T6.2**: O painel Plans mostra as métricas e o total da Fase 1, com captura como evidência. Os números são estimativas: a Fase 1 foi feita numa única sessão, e as janelas são aproximadas.

### Evidência T6 (2026-12-08)

- Período de trabalho: 2026-12-08T19:05:42Z a 2026-12-08T19:12:15Z. O T6 não tem linha própria em `## Métricas`: medir a si mesmo exigiria outro commit depois deste. Se quiser, dá para registrar depois com `firespecs metrics record T6`.
- AC-T6.1 — ok: `firespecs metrics record` gravou os T1 a T4 da Fase 1 a partir dos logs reais desta máquina, sem nenhum aviso de modelo sem preço. A regra das janelas é: do horário do pedido do usuário, tirado do log da sessão (só horário, sem conteúdo), até o commit que marcou o ticket como `COMPLETE`. O plano da Fase 1 ganhou a seção `## Como as métricas foram medidas`, com a janela de cada ticket e o que ela inclui. Total da Fase 1: 0h 50m 57s, 3.709.413 tokens, ~$2.15.
- Com a mesma regra, este plano também ganhou métricas dos T1 a T5. Total: 0h 45m 28s, 30.142.042 tokens, ~$11.90. Os "períodos de trabalho" anotados nas evidências acima eram mais curtos e nem sempre chegavam ao commit (o T1 terminava às 18:05:18Z, mas o commit é das 18:12:27Z), então ficou valendo a regra única.
- AC-T6.2 — ok: o painel mostra as métricas e o total da Fase 1 e deste plano. Captura em `docs/evidence/ticket-metrics-t6/painel-fase-1-e-metricas.png`. Os números são estimativas: a Fase 1 foi feita numa sessão só, e as janelas incluem conversa e outros passos.
- Correção no painel encontrada durante o T6: com o cartão recolhido, o botão do Total virava a seta sem mostrar nada. Agora, nesse caso, ele abre o cartão e mostra as métricas. Teste novo em `herdr/test/panel.test.mjs`, e o usuário confirmou no Herdr.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 84 passed; `node herdr/test/panel.test.mjs` → 7 passed; `herdr-app check herdr/mods/firespecs-plans` → passed.
- CI: run [48139262143](https://github.com/israelguido/FireSpecs/actions/runs/48139262143), `headSha 5ce246ad7f79aafb5eba9a6b1ccd28bec7dc6cf3`, `conclusion: success`, com 84 testes Rust e `7 passed` no painel.

## Como usar o progresso

- O plano começa em **0/6**. T1, T2 e T5 podem começar juntos (T5 só precisa do formato do T1); T3 depende do T2; T4 depende de T1, T2 e T3; T6 fecha o plano.
- Cada ticket só fecha com `cargo check --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passando e com o CI verde no commit do ticket.
- A partir deste plano, cada ticket registra as próprias métricas com `firespecs metrics start/stop` assim que o T4 estiver pronto.

## Fora deste plano

Métricas de outros agentes (Codex, OpenCode), cobrança real da conta Anthropic,
gráficos ao longo do tempo e métricas por execução do `firespecs run` (vêm na Fase 2,
reaproveitando os módulos daqui).

## Referências

- `docs/plans/firespecs-phase-2-execution-loop.plan.md`: começa depois deste plano.
- `docs/wiki/Painel-Plans-no-Herdr.md`: instalação atual do painel no layout `mine-plans`.
- `AGENTS.md`: regras de status, evidência e escopo.
