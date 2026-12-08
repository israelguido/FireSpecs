# Plan: FireSpecs Fase 2 — Loop de execução com engine mock

Status: AWAITING APPROVAL 2026-12-08 (aprovação retirada a pedido do usuário; nenhum ticket iniciado)
Slug: `firespecs-phase-2-execution-loop`

## Objetivo

Entregar o primeiro fluxo de ponta a ponta do FireSpecs, sem rede e sem custo:
`firespecs run T<n>` lê um ticket de um plano aprovado, executa a engine mock,
roda o comando de testes, aplica um quality gate e grava o status e a evidência
no plano e num histórico local em SQLite. `firespecs status` mostra o andamento.

O escopo foi escolhido pelo usuário em 2026-12-08. A spec original
(`.spec/init/project-phases.md`) não está no repositório; se ela aparecer e
divergir deste plano, a divergência deve ser apontada antes de seguir.

Ordem: este plano começa depois de `firespecs-ticket-metrics` (métricas por ticket)
estar completo, decisão do usuário em 2026-12-08. A partir daí, cada execução do
`run` grava tempo, tokens, custo e commit com os módulos daquele plano.

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Leitura do plano: tickets, dependências e status (F2-T1) | AC-T1.1–3 | — | agent | TO-DO |
| T2 | Histórico local em SQLite (F2-T2) | AC-T2.1–3 | — | agent | TO-DO |
| T3 | `firespecs run` com engine mock (F2-T3) | AC-T3.1–4 | T1, T2 | agent | TO-DO |
| T4 | Quality gate: doctor e testes obrigatórios (F2-T4) | AC-T4.1–3 | T3 | agent | TO-DO |
| T5 | Gravação de status e evidência no plano (F2-T5) | AC-T5.1–3 | T3 | agent | TO-DO |
| T6 | `firespecs status` (F2-T6) | AC-T6.1–2 | T1, T2 | agent | TO-DO |

## T1 · Leitura do plano

- **AC-T1.1**: Um parser lê o cabeçalho `Status:` e a tabela da seção `## Tickets` (colunas `#`, `What it delivers`, `Satisfies`, `Blocked by`, `Owner`, `Status`). Os status reconhecidos são `TO-DO`, `IN PROGRESS`, `BLOCKED (motivo)` e `COMPLETE (evidência)`. Os planos da Fase 1 e da Fase 2 são lidos sem erro.
- **AC-T1.2**: O plano vem de `--plan <arquivo>`. Sem a opção, usa o plano `APPROVED` em `docs/plans/` que tem um ticket `IN PROGRESS`. Se não houver exatamente um, retorna 2 e lista os candidatos.
- **AC-T1.3**: Fixtures cobrem um plano válido, tabela sem coluna obrigatória, status desconhecido, ID duplicado e dependência para ticket inexistente. Todos os inválidos retornam 2, com o arquivo e a linha.

## T2 · Histórico em SQLite

- **AC-T2.1**: O banco fica em `.firespecs/state.db`, criado sob demanda. O diretório recebe um `.gitignore` próprio com `*`, para não sujar a worktree nem alterar o `.gitignore` do usuário. O SQLite é embutido (`rusqlite` com `bundled`), sem depender de biblioteca do sistema.
- **AC-T2.2**: O esquema tem versão e migrações. Ele registra cada execução (plano, ticket, início, fim, resultado, código de saída) e suas evidências (comando, código de saída, duração e um trecho limitado da saída). Abrir um banco de versão mais nova que a suportada retorna 2.
- **AC-T2.3**: Os testes usam diretórios temporários e cobrem criação, migração de um banco vazio, gravação e leitura de execuções e evidências, e o banco de versão desconhecida.

## T3 · `firespecs run` com engine mock

- **AC-T3.1**: `firespecs run T<n>` só executa se o plano estiver `APPROVED`, se o ticket existir e se todas as dependências estiverem `COMPLETE`. Caso contrário, retorna 3 e diz o que falta. Ticket já `COMPLETE` retorna 0 sem executar nada, a menos que `--rerun` seja passado.
- **AC-T3.2**: A engine mock é determinística e não lê credenciais nem acessa a rede. Os testes controlam o resultado dela (sucesso ou falha) por configuração. Engine com falha retorna 1.
- **AC-T3.3**: Um lock em `.firespecs/` impede duas execuções simultâneas no mesmo repositório; a segunda retorna 3. Interrupção com Ctrl-C registra a execução como interrompida, marca o ticket como `BLOCKED (interrompido)`, libera o lock e retorna 130.
- **AC-T3.4**: `run` nunca faz commit. `auto_commit = true` retorna 2, com a mensagem de que o recurso ainda não é suportado.

## T4 · Quality gate

- **AC-T4.1**: Antes da engine, `run` aplica as checagens do doctor. Com algum pré-requisito ausente, retorna 3 sem executar a engine nem os testes e sem mexer no plano. A worktree é avaliada sem considerar `.firespecs/`.
- **AC-T4.2**: Depois da engine, `run` executa `tests.command` com tempo limite configurável. Com `tests.required = true`, o ticket só passa no gate se os testes retornarem 0. Teste que falha, estoura o tempo ou não roda reprova o gate e retorna 1.
- **AC-T4.3**: Os testes usam executáveis simulados para cobrir: gate aprovado, testes falhando, tempo limite estourado e pré-requisito ausente. Nenhum teste chama APIs de IA.

## T5 · Status e evidência no plano

- **AC-T5.1**: No início, `run` marca o ticket como `IN PROGRESS`. Com o gate aprovado, marca `COMPLETE (evidência)`; reprovado, marca `BLOCKED (motivo)`. A evidência curta cita o ID da execução no banco, o comando de testes e o código de saída.
- **AC-T5.2**: Só a célula de status do ticket e uma seção `### Evidência T<n> (run <id>)` mudam. O resto do arquivo fica igual byte a byte, inclusive finais de linha. A escrita é atômica (arquivo temporário e `rename`), e o painel Plans do Herdr continua lendo o plano.
- **AC-T5.3**: Nenhum segredo vai para o plano: a evidência não inclui variáveis de ambiente nem a saída completa dos testes, que fica só no banco. Os testes colocam uma chave falsa no ambiente e verificam que ela não aparece no plano.

## T6 · `firespecs status`

- **AC-T6.1**: `firespecs status` mostra o plano, o status geral, o progresso no formato `n/m` (só tickets `COMPLETE` contam) e, para cada ticket, o status, as dependências pendentes e a última execução registrada no banco. Retorna 0.
- **AC-T6.2**: Sem banco, mostra o plano sem histórico. Plano inválido retorna 2, como no T1. Os testes cobrem os dois casos e um plano com tickets em todos os status.

## Como usar o progresso

- O plano começa em **0/6**. T1 e T2 podem andar em paralelo. T3 depende dos dois; T4 e T5 dependem do T3 e podem andar em paralelo; T6 depende de T1 e T2.
- Cada ticket só fecha com `cargo check --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passando localmente e com o CI da Fase 1 verde no commit do ticket.
- Use `IN PROGRESS` ao começar e `BLOCKED (motivo)` se precisar parar. Só registre `COMPLETE (evidência)` com todos os critérios do ticket verificados.

## Fora desta fase

Integração real com Claude Code ou Codex, credenciais de provedores, execução de
vários tickets em paralelo, worktrees criadas pelo FireSpecs, `auto_commit`, TUI e
dashboard próprio.

## Referências

- `docs/plans/firespecs-phase-1-foundation.plan.md`: base entregue (CLI, `firespecs.toml`, `init`, `doctor`, CI).
- `AGENTS.md`: regras de status, evidência e escopo.
- [Receita do layout Plans](https://github.com/FBisca/herdr-app-mods/blob/main/plans/RECIPE.md).
