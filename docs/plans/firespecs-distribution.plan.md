# Plan: FireSpecs — Instalar uma vez e usar em qualquer projeto

Status: APPROVED 2026-12-08 (nenhum ticket iniciado)
Slug: `firespecs-distribution`

## Objetivo

Hoje o `firespecs` só existe onde o repositório foi clonado e compilado: é
preciso ter Rust, clonar e rodar `cargo install --path .`, e o painel do Herdr
procura o binário em `target/` do próprio checkout. O usuário quer instalar o
comando uma vez na máquina e rodar `firespecs init` em qualquer projeto, de
qualquer linguagem, sem clonar o FireSpecs.

Ao fim do plano:

1. Cada tag `v*` publica binários prontos nas Releases do GitHub (o repositório é público).
2. Um comando de uma linha instala ou atualiza o `firespecs` em `~/.local/bin`, sem Rust e sem `sudo`.
3. `firespecs init` prepara qualquer projeto, sem supor que ele é Rust.
4. `firespecs doctor` diz se o comando está no PATH e qual versão está rodando.

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Workflow de release com binários por plataforma (D-T1) | AC-T1.1–4 | — | agent | TO-DO |
| T2 | Instalador de uma linha para Linux, macOS e Windows (D-T2) | AC-T2.1–5 | T1 | agent | TO-DO |
| T3 | `init` para qualquer projeto: comando de teste detectado e `docs/plans/` (D-T3) | AC-T3.1–4 | — | agent | TO-DO |
| T4 | `doctor` mostra o PATH e a versão (D-T4) | AC-T4.1–3 | — | agent | TO-DO |
| T5 | Documentação, regra no AGENTS.md e primeira release instalada do zero (D-T5) | AC-T5.1–4 | T1, T2, T3, T4 | agent | TO-DO |

## T1 · Workflow de release

- **AC-T1.1**: `.github/workflows/release.yml` roda em push de tag `v*`. Antes de compilar, roda a mesma bateria do CI (fmt, clippy, testes Rust e testes do painel); se a bateria falhar, nada é publicado.
- **AC-T1.2**: Compila para `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (binários estáticos), `x86_64-apple-darwin`, `aarch64-apple-darwin` e `x86_64-pc-windows-msvc`. Cada alvo vira um arquivo `firespecs-<versão>-<alvo>.tar.gz` (`.zip` no Windows) e há um `SHA256SUMS` com todos.
- **AC-T1.3**: A release do GitHub é criada com esses arquivos e as notas geradas pelos commits desde a tag anterior. A versão da tag precisa ser igual à do `Cargo.toml`; se não for, o workflow falha antes de publicar.
- **AC-T1.4**: O workflow é testado sem publicar nada (`workflow_dispatch` com `dry_run`, que compila e guarda os arquivos como artefatos do run). Criar e enviar a tag da primeira release fica para o T5, com aprovação explícita do usuário.

## T2 · Instalador de uma linha

- **AC-T2.1**: `install.sh` na raiz do repositório. `curl -fsSL https://raw.githubusercontent.com/israelguido/FireSpecs/master/install.sh | sh` detecta o sistema e a arquitetura, baixa o arquivo da última release, confere o SHA-256 com o `SHA256SUMS` e instala em `~/.local/bin/firespecs`. Não usa `sudo` nem altera arquivos de configuração do shell.
- **AC-T2.2**: `FIRESPECS_VERSION=v0.3.0` fixa a versão e `FIRESPECS_INSTALL_DIR` troca a pasta. Rodar de novo atualiza. A troca do binário é atômica, e um checksum que não confere aborta sem tocar no binário instalado.
- **AC-T2.3**: Se a pasta não estiver no PATH, o script termina dizendo a linha exata a acrescentar ao shell do usuário, mas não a acrescenta sozinho. No fim, mostra `firespecs --version`.
- **AC-T2.4**: `install.ps1` faz o mesmo no Windows (`irm …/install.ps1 | iex`), instalando em `%LOCALAPPDATA%\firespecs\bin`.
- **AC-T2.5**: Testes no CI rodam o `install.sh` contra uma release falsa servida localmente: instalação, atualização, versão fixada, checksum errado (aborta sem trocar nada) e sistema não suportado (sai com 2 e explica).

## T3 · `init` para qualquer projeto

- **AC-T3.1**: `firespecs init` detecta o comando de teste pelo projeto: `Cargo.toml` → `cargo test`; `package.json` com script `test` → `npm test` (ou `pnpm`/`yarn`/`bun`, pelo lockfile); `pyproject.toml` ou `pytest.ini` → `pytest`; `go.mod` → `go test ./...`; `Makefile` com alvo `test` → `make test`. Sem detecção, o `firespecs.toml` sai com o comando de teste vazio e um comentário dizendo o que preencher. `--test-command "<cmd>"` força o comando.
- **AC-T3.2**: O `init` cria `docs/plans/` com um `README.md` curto que explica o formato dos planos (Status, tabela de Tickets, critérios e evidência), para os planos, as métricas e o painel do Herdr funcionarem no projeto.
- **AC-T3.3**: Continua sem sobrescrever nada que já exista (vale também para `docs/plans/README.md`). Rodar duas vezes é seguro.
- **AC-T3.4**: Testes com projetos temporários de cada tipo (Rust, Node com cada lockfile, Python, Go, Make e sem tipo), mais `--test-command` e a segunda execução.

## T4 · `doctor` mostra o PATH e a versão

- **AC-T4.1**: Nova linha no `doctor`: `firespecs: 0.3.0 (/home/…/.local/bin/firespecs)`, com o caminho do binário em execução e se é o mesmo que o `firespecs` do PATH.
- **AC-T4.2**: Se o comando não está no PATH, ou o do PATH é outro binário, a linha vira aviso (não falha) com a correção: a linha do instalador ou o ajuste do PATH.
- **AC-T4.3**: Testes cobrem os três casos: no PATH e igual; fora do PATH; outro binário no PATH.

## T5 · Documentação e primeira release

- **AC-T5.1**: O README começa pela instalação de uma linha e pelo `firespecs init` num projeto qualquer; compilar do código-fonte passa para uma seção depois. Nova página na wiki, `docs/wiki/Instalacao.md`, com atualização, desinstalação (apagar o binário) e solução de problemas de PATH.
- **AC-T5.2**: O `AGENTS.md` ganha uma regra para agentes de qualquer modelo: usar `firespecs` do PATH; se o comando não existir, avisar e propor o instalador, em vez de compilar por conta própria.
- **AC-T5.3** (número ajustado em 2026-12-08: a `v0.2.0` saiu antes, com o botão de aprovar): Com aprovação explícita do usuário, `Cargo.toml` vai para `0.3.0` e a tag `v0.3.0` é criada e enviada. A release sai com os 5 binários e o `SHA256SUMS`.
- **AC-T5.4**: Evidência de ponta a ponta numa máquina limpa (contêiner Linux sem Rust): instalador de uma linha → `firespecs --version` → `firespecs init` num projeto Node de exemplo → `firespecs doctor`, com a saída de cada passo.

## Fora do escopo

- Publicar no crates.io, Homebrew, AUR ou winget. Isso pode ser um plano seguinte, decidido à parte, porque publicar no crates.io não tem volta.
- `firespecs self-update` (rodar o instalador de novo já atualiza).
- Instalar o painel do Herdr a partir do binário (`firespecs herdr install`); hoje ele continua vindo do `herdr/install.sh` do repositório.
- Medir tokens e custo de agentes que não são o Claude Code; o `firespecs metrics` continua lendo só os logs do Claude Code.
