# Plan: FireSpecs Fase 1 — Foundation

Status: COMPLETE 2026-12-08
Slug: `firespecs-phase-1-foundation`

## Objetivo

Preparar a base do FireSpecs em Rust: binário e biblioteca, CLI, configuração TOML,
diagnóstico local e CI. O arquivo original `.spec/init/project-phases.md` continua
sendo a especificação do FireSpecs; este arquivo é a visão da Fase 1 para o painel
Plans do Herdr. O plano está aguardando aprovação para implementar; este arquivo não dispara agentes.

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Base Rust, CLI e tipos de erro (F1-T1) | AC-T1.1–3 | — | agent | COMPLETE (commit 5f01c46; check/fmt/clippy ok, cargo test 8/8; ver Evidência T1) |
| T2 | Configuração TOML tipada e init sem sobrescrever (F1-T2) | AC-T2.1–3 | T1 | agent | COMPLETE (check/fmt/clippy ok, cargo test 20/20; ver Evidência T2) |
| T3 | Doctor e testes com fixtures (F1-T3) | AC-T3.1–3 | T2 | agent | COMPLETE (check/fmt/clippy ok, cargo test 27/27; ver Evidência T3) |
| T4 | CI com fmt, clippy e cargo test (F1-T4) | AC-T4.1–2 | T1 | agent | COMPLETE (CI verde no commit 6e9b261, run 48108368179; ver Evidência T4) |

## Métricas

| # | Tempo | Tokens | Custo (USD) | Commit |
| --- | --- | --- | --- | --- |
| T1 | 0h 02m 40s | 598.926 | ~$0.41 | 5f01c46 |
| T2 | 0h 02m 51s | 617.268 | ~$0.54 | 77a8b03 |
| T3 | 0h 25m 56s | 1.017.291 | ~$0.72 | 058ec90 |
| T4 | 0h 19m 30s | 1.475.928 | ~$0.48 | 6e9b261 |

## Como as métricas foram medidas

Registradas depois, em 2026-12-08, com `firespecs metrics record` (ticket T6 de `firespecs-ticket-metrics`). A fonte são os logs reais do Claude Code desta máquina. Os valores são **estimativas**.

- **Janela:** do horário do pedido do usuário que liberou o ticket (no log da sessão) até o commit que marcou o ticket como `COMPLETE`. A Fase 1 foi feita numa única sessão, então cada janela inclui também o que aconteceu nela: perguntas, criação do repositório e outros commits.
- **Commit:** o commit de código do ticket.
- **Custo:** preços de tabela da API conferidos em 2026-12-08 (ver `src/pricing.rs`). Planos por assinatura não cobram por token.

| # | Janela (UTC) | Como foi definida |
| --- | --- | --- |
| T1 | 15:41:12 – 15:43:52 | Pedido de aprovação do T1 → commit `1627659` (T1 COMPLETE) |
| T2 | 15:46:52 – 15:49:43 | "pode iniciar a tarefa T2" → commit `77a8b03` |
| T3 | 15:50:49 – 16:16:45 | "pode iniciar a tarefa T3" → commit `058ec90`; inclui a pergunta sobre as ACs restantes |
| T4 | 16:20:14 – 16:39:44 | Liberação do T4 → commit `ed181b1` (T4 COMPLETE); inclui a criação do repositório no GitHub |

## T1 · Base Rust, CLI e tipos de erro

- **AC-T1.1**: O crate expõe binário `firespecs` e biblioteca; `cargo check --all-targets` passa e o `Cargo.lock` está versionado.
- **AC-T1.2**: `cargo run -- --help` retorna 0 e lista `init` e `doctor`; argumento inválido retorna 2 com mensagem útil. Subcomandos ainda não implementados não simulam sucesso.
- **AC-T1.3**: Testes cobrem os códigos do contrato quando aplicáveis: 0 sucesso, 1 falha, 2 configuração/uso inválido, 3 bloqueado. O código 130 é reservado para interrupção quando esse fluxo existir.

### Evidência T1 (2026-12-08, rustc/cargo 1.98.1)

- AC-T1.1 — ok: `Cargo.toml` define lib `firespecs` (`src/lib.rs`) e bin `firespecs` (`src/main.rs`); `cargo check --all-targets` → exit 0; `Cargo.lock` versionado no commit `5f01c46` (`git ls-files --error-unmatch Cargo.lock` ok). Repositório git criado em 2026-12-08 com autorização do usuário; verificações refeitas sobre o estado commitado.
- AC-T1.2 — ok: `cargo run -- --help` → exit 0, lista `init` e `doctor`; `cargo run -- bogus` → exit 2, "unrecognized subcommand 'bogus'"; `init`/`doctor` → exit 1, "`<cmd>` is not implemented yet".
- AC-T1.3 — ok: `cargo test` → 8 passed, 0 failed (`tests/cli.rs`: valores 0/1/2/3/130 e mapeamento `Error` → código; 130 só reservado).
- Extras: `cargo fmt --all -- --check` → exit 0; `cargo clippy --all-targets -- -D warnings` → exit 0.

## T2 · Configuração TOML tipada e init seguro

- **AC-T2.1**: Em um repositório temporário vazio, `firespecs init` cria `firespecs.toml` e os modelos da spec nos caminhos esperados. A configuração criada é carregável pelo parser tipado.
- **AC-T2.2**: Rodar `init` novamente ou rodá-lo com arquivos próprios já presentes preserva o conteúdo byte a byte. Testes cobrem os dois cenários.
- **AC-T2.3**: Fixtures cobrem TOML válido, malformado e campo com tipo inválido. Entradas inválidas retornam 2 com indicação do arquivo ou campo. Os padrões incluem engine mock, teste obrigatório e `auto_commit = false`.

### Evidência T2 (2026-12-08, rustc/cargo 1.98.1)

- Decisão: as specs `.spec/init/*` e o `fireloop.toml` de referência não existem no repositório. O esquema e os modelos abaixo foram aprovados pelo usuário em 2026-12-08 como substitutos:
  `[project] name, spec_dir = ".spec"`, `[engine] kind = "mock"`, `[tests] command = "cargo test", required = true`, `[git] auto_commit = false`; modelos `init/project-description.md`, `init/project-phases.md` e `init/user-stories.md` dentro de `spec_dir`. Campos ausentes usam o padrão; campos e engines desconhecidos são rejeitados.
- AC-T2.1 — ok: `tests/init.rs::init_in_empty_dir_creates_loadable_config_and_templates`: `firespecs init` num diretório temporário vazio → exit 0, cria `firespecs.toml` e os 3 modelos, e `Config::load` carrega o arquivo gerado.
- AC-T2.2 — ok: `second_init_preserves_everything_byte_for_byte` (segunda execução depois de editar os arquivos) e `init_with_preexisting_user_files_keeps_them_and_fills_the_rest` (config e modelo próprios, com BOM e CRLF, preservados; usa o `spec_dir` da config existente). Os arquivos são criados com `create_new`, sem sobrescrever.
- AC-T2.3 — ok: fixtures em `tests/fixtures/config/` (`valid`, `minimal`, `malformed`, `invalid_type`, `unknown_engine`). Inválidos → `Error::Usage`/exit 2, com o caminho do arquivo, linha e campo na mensagem (ex.: `firespecs.toml: TOML parse error at line 5, column 15 … auto_commit = "yes" … expected a boolean`). `init` sobre config inválida → exit 2 sem escrever nada. Padrões verificados em `defaults_are_mock_required_tests_and_no_auto_commit`.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 20 passed, 0 failed (cli 8, config 7, init 5).
- Dependências novas: `serde` (derive) e `toml`.

## T3 · Doctor e fixtures

- **AC-T3.1**: `firespecs doctor` informa separadamente o resultado das checagens de diretório de trabalho, Git, worktree limpa ou explicitamente isolada, executável e versão do engine, credenciais quando aplicáveis e disponibilidade do comando de testes.
- **AC-T3.2**: Pré-requisito obrigatório ausente retorna 3 e aponta o que corrigir. O engine mock não exige credenciais externas. O diagnóstico não mostra segredos e não executa a suíte de testes do projeto.
- **AC-T3.3**: A suíte usa repositórios temporários e executáveis simulados para cobrir ambiente válido, dependência ausente e worktree suja. Nenhum teste chama APIs de IA ou depende de conta paga.

### Evidência T3 (2026-12-08, rustc/cargo 1.98.1, git 2.56.1)

- Decisão: sem spec para "explicitamente isolada", o usuário aprovou em 2026-12-08 que alterações pendentes só são aceitas numa worktree vinculada (`git worktree add`). Com alterações no checkout principal, o resultado é 3.
- AC-T3.1 — ok: `firespecs doctor` imprime uma linha por checagem (`[ok  ]`, `[warn]`, `[FAIL]`, `[skip]`): `working directory` (diretório e `firespecs.toml`), `git` (executável e versão), `worktree` (repositório, limpa ou isolada), `engine` (mock embutido e versão), `credentials` (não exigidas no mock) e `test command` (executável localizado no PATH, sem rodar).
- AC-T3.2 — ok: pré-requisito ausente → exit 3, com uma linha `fix:` (ex.: "fix: install Git and make sure `git` is on PATH"). Config inválida → exit 2. O mock não lê credenciais. Os testes colocam `ANTHROPIC_API_KEY`/`OPENAI_API_KEY` falsas no ambiente e verificam que não aparecem na saída. O runner simulado cria um arquivo-marcador se executado, e os testes verificam que ele nunca é criado.
- AC-T3.3 — ok: `tests/doctor.rs` (9 testes) usa repositório temporário, PATH isolado com `git` por symlink e runner `fake-tests` simulado, ambiente limpo (`env_clear`, `GIT_CONFIG_GLOBAL=/dev/null`). Cenários: ambiente válido, git ausente, comando de teste obrigatório ausente, comando opcional ausente (warn, exit 0), worktree suja no checkout principal (3), worktree vinculada suja (isolada, exit 0), fora de repositório (3), sem config (3, sugere `firespecs init`) e config inválida (2). Nenhuma chamada de rede ou API.
- Comandos: `cargo check --all-targets` → 0; `cargo fmt --all -- --check` → 0; `cargo clippy --all-targets -- -D warnings` → 0; `cargo test` → 27 passed, 0 failed (cli 6, config 7, doctor 9, init 5).
- Limitação conhecida: o programa de `tests.command` é a primeira palavra separada por espaço; caminhos com espaços ou aspas não são interpretados. Os testes de doctor só rodam em Unix (`#![cfg(unix)]`).

## T4 · CI

- **AC-T4.1**: Em checkout limpo, o CI roda `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test`. Falha em qualquer etapa deixa o check vermelho.
- **AC-T4.2**: A execução não depende de credenciais de provedores de IA. Para concluir, vincular uma execução verde ao commit avaliado.

### Evidência T4 (2026-12-08)

- Workflow: `.github/workflows/ci.yml`, em push e pull_request, no `ubuntu-latest`. Rust stable via `rustup` (rustc 1.100.1 no runner), sem actions de terceiros além de `actions/checkout@v4`, com `permissions: contents: read`. Uma etapa por comando.
- AC-T4.1 — ok: checkout limpo (`actions/checkout`) roda `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test`, em etapas separadas. O log da run 48108368179 mostra as três etapas e `cargo test` com 27 passed, 0 failed (6 + 7 + 9 + 5). Falha vermelha verificada: o branch descartável `t4-ci-red-check` (commit `4d8e2f4`, `pub   mod cli;`) gerou a run [48108578859](https://github.com/israelguido/FireSpecs/actions/runs/48108578859) com `conclusion: failure` na etapa Format ("Diff in src/lib.rs", exit code 1). O branch foi apagado em seguida; o `master` não foi alterado.
- AC-T4.2 — ok: o workflow não usa `secrets` nem variáveis de provedores de IA, e os testes não chamam APIs. Execução verde vinculada ao commit avaliado: run [48108368179](https://github.com/israelguido/FireSpecs/actions/runs/48108368179), `headSha 6e9b2610edfa3833a8f07fce53e8a51cdce52e66`, `conclusion: success`.

## Como usar o progresso

- O plano começa em **0/4** porque nenhum aceite foi verificado nesta conversão. T1 libera T2 e T4; T2 libera T3. T4 pode andar em paralelo com T2/T3, desde que não altere os mesmos arquivos.
- Use `IN PROGRESS` ao começar e `BLOCKED (motivo)` se precisar parar. O painel associa agentes locais ao ticket pelo nome quando a sessão é auxiliar; use nomes como `t1-base` e `t4-ci`.
- Só registre `COMPLETE (evidência)` quando o responsável pela revisão confirmar todos os critérios do ticket. A barra lê esse status no Markdown: ela não executa testes nem verifica a evidência por conta própria. Deixe a atualização final com o coordenador para evitar marcações divergentes entre worktrees.
- Teste visual sem alterar o progresso oficial: numa cópia descartável do repo, confirme que os quatro tickets aparecem e marque um como `COMPLETE (simulação)` para conferir **1/4**. Descarte a cópia ao terminar.

## Fora desta fase

Banco SQLite, integração real com Claude ou Codex, execução de agentes, quality gates
do orquestrador e dashboard próprio. Nenhuma alteração ao layout do Herdr é necessária
para preparar este arquivo.

## Referências

- `.spec/init/project-phases.md`: lista original da Fase 1.
- `project-description.md`: requisitos FR01, FR03, FR10, FR12 e contrato de CLI.
- `user-stories.md`: US01.
- `fireloop.toml`: configuração de referência da spec original; o novo nome previsto é `firespecs.toml`.
- [Receita do layout Plans](https://github.com/FBisca/herdr-app-mods/blob/main/plans/RECIPE.md).
