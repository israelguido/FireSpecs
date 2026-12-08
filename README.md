<div align="center">

# FireSpecs

**Execute trabalho guiado por specs e acompanhe o progresso com evidências.**

[![CI](https://github.com/israelguido/FireSpecs/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/israelguido/FireSpecs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg?logo=rust)](https://www.rust-lang.org)
[![Edition](https://img.shields.io/badge/edition-2021-orange.svg)](Cargo.toml)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg?logo=linux&logoColor=white)](.github/workflows/ci.yml)

[![Code style: rustfmt](https://img.shields.io/badge/code%20style-rustfmt-informational.svg)](.github/workflows/ci.yml)
[![Lint: clippy](https://img.shields.io/badge/lint-clippy%20--D%20warnings-informational.svg)](.github/workflows/ci.yml)
[![Offline tests](https://img.shields.io/badge/tests-offline%2C%20no%20API%20keys-success.svg)](tests)
[![Phase](https://img.shields.io/badge/fase%201-completa-success.svg)](docs/plans/firespecs-phase-1-foundation.plan.md)
[![Phase 2](https://img.shields.io/badge/fase%202-aprovada%200%2F6-blue.svg)](docs/plans/firespecs-phase-2-execution-loop.plan.md)

</div>

---

FireSpecs é uma CLI em Rust que transforma planos em Markdown em trabalho rastreável: cada ticket tem critérios de aceitação, e só é dado como concluído com a evidência registrada no próprio plano. Os planos seguem o formato lido pelo painel Plans do [Herdr](https://github.com/FBisca/herdr-app-mods/tree/main/plans).

> **Estado atual:** Fase 1 (fundação) concluída: `init` e `doctor`. A execução de tickets (`run`) e o resumo (`status`) chegam na [Fase 2](docs/plans/firespecs-phase-2-execution-loop.plan.md).

## Documentação

- [Como usar](docs/wiki/Como-usar.md): instalação, primeiro uso, `firespecs.toml`, códigos de saída e worktrees.
- [Painel Plans no Herdr](docs/wiki/Painel-Plans-no-Herdr.md): acompanhar os planos com barra de progresso.
- [Fluxo de tickets](docs/wiki/Fluxo-de-tickets.md): de plano aprovado a ticket concluído com evidência.

## Comandos

| Comando | O que faz | Disponível |
| --- | --- | --- |
| `firespecs init` | Cria `firespecs.toml` e os modelos de spec em `.spec/init/`, sem sobrescrever nada | ✅ |
| `firespecs doctor` | Verifica diretório, Git, worktree, engine, credenciais e comando de testes | ✅ |
| `firespecs metrics start\|stop\|record\|show` | Mede tempo, tokens e custo estimado de cada ticket e grava em `## Métricas` no plano | ✅ |
| `firespecs plan approve <plano>` | Aprova um plano `AWAITING APPROVAL` (só a linha `Status:` muda; sem commit) | ✅ |
| `firespecs plan delete [--force] <plano>` | Apaga o arquivo do plano (sem commit). Recusa quando o git não conseguiria recuperá-lo ou há ticket `IN PROGRESS`; lista os arquivos que citam o plano e mostra como restaurar | ✅ |
| `firespecs ticket approve\|move\|unapprove <plano> <T#>` | Põe tickets na fila de execução (`## Fila`), reordena com `move --to <n>` e tira da fila, sem passar à frente de um bloqueador; sem commit | ✅ |
| `firespecs run T<n>` | Executa um ticket com a engine mock e grava a evidência no plano | Fase 2 |
| `firespecs status` | Mostra o progresso do plano no terminal | Fase 2 |

## Instalação

Requer Rust stable e Git.

```bash
git clone git@github.com:israelguido/FireSpecs.git
cd FireSpecs
cargo install --path .
firespecs --help
```

## Início rápido

Na raiz de um repositório Git:

```bash
firespecs init
git add firespecs.toml .spec && git commit -m "firespecs init"
firespecs doctor
```

```text
[ok  ] working directory: /caminho/do/projeto (firespecs.toml loaded)
[ok  ] git: git version 2.56.1 (/usr/bin/git)
[ok  ] worktree: clean (main checkout)
[ok  ] engine: mock (built-in, firespecs 0.2.0)
[ok  ] credentials: not required for the mock engine
[ok  ] test command: `cargo` found at ~/.cargo/bin/cargo (not run)
```

Quando uma checagem falha, a linha seguinte diz como corrigir. O `doctor` nunca roda a suíte de testes e nunca mostra segredos.

## Configuração

```toml
[project]
name = "meu-projeto"
spec_dir = ".spec"

[engine]
kind = "mock"            # sem rede e sem credenciais

[tests]
command = "cargo test"   # o comando de testes do seu projeto
required = true

[git]
auto_commit = false
```

Campos ausentes recebem esses padrões. Configuração inválida termina com código 2, indicando arquivo, linha e campo.

## Códigos de saída

| Código | Significado |
| --- | --- |
| `0` | Sucesso |
| `1` | Falha na execução |
| `2` | Uso ou configuração inválidos |
| `3` | Bloqueado por pré-requisito ausente |
| `130` | Interrompido (reservado; chega com o `run`) |

## Desenvolvimento

```bash
cargo check --all-targets
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

O CI roda as três últimas etapas a cada push e pull request. Os testes usam repositórios temporários e executáveis simulados: nenhum depende de rede, conta paga ou chave de API.

O trabalho é organizado em planos em [`docs/plans/`](docs/plans), com as regras para agentes em [`AGENTS.md`](AGENTS.md).

## Licença

Distribuído sob a licença MIT. Veja [`LICENSE`](LICENSE).
