# Plan: FireSpecs — Métricas por ticket

Status: APPROVED 2026-12-08 (T1 e T2 completos, T3 iniciado)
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
| T3 | Tabela de preços e estimativa em USD (M-T3) | AC-T3.1–3 | T2 | agent | IN PROGRESS |
| T4 | Comandos `firespecs metrics` (M-T4) | AC-T4.1–4 | T1, T2, T3 | agent | TO-DO |
| T5 | Métricas no painel Plans com seta para recolher (M-T5) | AC-T5.1–4 | T1 | agent | TO-DO |
| T6 | Métricas da Fase 1 como demonstração (M-T6) | AC-T6.1–2 | T4, T5 | agent | TO-DO |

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

## T4 · Comandos `firespecs metrics`

- **AC-T4.1**: `firespecs metrics start T<n>` registra o início do ticket em `.firespecs/metrics.json` (o diretório recebe um `.gitignore` próprio com `*`). `firespecs metrics stop T<n>` fecha a janela, coleta tokens e custo, pega o commit de `HEAD` (ou `--commit <hash>`) e grava a linha do ticket na seção `## Métricas`.
- **AC-T4.2**: `firespecs metrics record T<n> --from <ISO> --to <ISO> [--commit <hash>]` grava métricas de uma janela informada, para tickets já concluídos. `firespecs metrics show [--plan]` imprime a tabela com o total do plano.
- **AC-T4.3**: O plano vem de `--plan <arquivo>`. Sem a opção, usa o plano `APPROVED` em `docs/plans/` que tem um ticket `IN PROGRESS`; se não houver exatamente um, retorna 2 e lista os candidatos (mesma regra do AC-T1.2 da Fase 2). `stop` sem `start` correspondente retorna 3 e sugere `record`.
- **AC-T4.4**: Testes de ponta a ponta com repositório temporário, logs sintéticos e preços de teste cobrem `start`/`stop`, `record`, `show` e os erros. O tempo é medido pelo relógio do sistema e mostrado como `Xh MMm SSs`.

## T5 · Métricas no painel Plans

- **AC-T5.1**: O mod do painel vira um fork versionado neste repositório, em `herdr/mods/firespecs-plans/`, com um script `herdr/install.sh` que copia o mod para `~/.config/herdr-app/mods/` e troca o mod `plans` pelo `firespecs-plans` no layout `mine-plans`. `herdr-app check` passa.
- **AC-T5.2**: Cada ticket com métricas ganha uma seta (▸/▾) ao lado do ID. Expandido, mostra uma linha com tempo, tokens, custo e commit. O cabeçalho do cartão mostra o total do plano (tempo, tokens, custo) e uma seta que recolhe ou expande as métricas de todos os tickets de uma vez.
- **AC-T5.3**: O estado aberto/fechado de cada plano e ticket persiste entre recargas do Herdr. Por padrão, as métricas aparecem expandidas. Tickets sem métricas não mostram seta.
- **AC-T5.4**: Evidência por capturas (`herdr-app shot`) do painel com métricas expandidas, recolhidas por ticket e recolhidas no plano inteiro, e depois de recarregar o Herdr.

## T6 · Métricas da Fase 1

- **AC-T6.1**: Com `firespecs metrics record`, os tickets T1 a T4 da Fase 1 ganham métricas a partir dos logs reais desta máquina. As janelas vêm dos horários dos pedidos e dos commits de cada ticket, e o plano registra como cada janela foi definida.
- **AC-T6.2**: O painel Plans mostra as métricas e o total da Fase 1, com captura como evidência. Os números são estimativas: a Fase 1 foi feita numa única sessão, e as janelas são aproximadas.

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
