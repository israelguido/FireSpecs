# Como usar

## Instalação

Requer Rust (testado com 1.98 e 1.100) e Git.

```bash
git clone git@github.com:israelguido/FireSpecs.git
cd FireSpecs
cargo install --path .     # instala o binário firespecs em ~/.cargo/bin
firespecs --help
```

Sem instalar, use `cargo run -- <comando>` dentro da pasta do FireSpecs, ou chame o binário pelo caminho: `cargo build --release` gera `target/release/firespecs`.

## Primeiro uso num projeto

Rode na raiz de um repositório Git:

```bash
firespecs init
git add firespecs.toml .spec && git commit -m "firespecs init"
firespecs doctor
```

O `init` cria quatro arquivos e nunca sobrescreve os que já existem:

```text
created  firespecs.toml
created  .spec/init/project-description.md
created  .spec/init/project-phases.md
created  .spec/init/user-stories.md
```

Faça o commit antes do `doctor`: com alterações pendentes no checkout principal, ele termina com código 3. Com tudo em ordem, as seis checagens passam:

```text
[ok  ] working directory: /caminho/do/projeto (firespecs.toml loaded)
[ok  ] git: git version 2.56.1 (/usr/bin/git)
[ok  ] worktree: clean (main checkout)
[ok  ] engine: mock (built-in, firespecs 0.2.0)
[ok  ] credentials: not required for the mock engine
[ok  ] test command: `cargo` found at /home/voce/.cargo/bin/cargo (not run)
```

Quando uma checagem falha, a linha seguinte diz como corrigir (`fix: ...`). O `doctor` só localiza o comando de testes; não roda a suíte.

## firespecs.toml

```toml
[project]
name = "meu-projeto"      # nome da pasta, por padrão
spec_dir = ".spec"        # onde ficam as specs

[engine]
kind = "mock"             # única engine da Fase 1; não usa rede nem credenciais

[tests]
command = "cargo test"    # troque pelo comando do seu projeto (npm test, pytest...)
required = true           # se false, comando ausente vira só aviso

[git]
auto_commit = false
```

Campos ausentes recebem esses padrões. Campos desconhecidos e valores com tipo errado fazem o comando terminar com código 2, indicando arquivo, linha e campo.

## Códigos de saída

| Código | Significado | Exemplo |
| --- | --- | --- |
| 0 | Sucesso | `doctor` com tudo ok |
| 1 | Falha na execução | erro de leitura ou escrita |
| 2 | Uso ou configuração inválidos | argumento desconhecido, `auto_commit = "yes"` |
| 3 | Bloqueado por pré-requisito | Git ausente, worktree suja, sem `firespecs.toml` |
| 130 | Interrompido (Ctrl-C) | reservado; entra com o `run` na Fase 2 |

## Worktrees

Com alterações pendentes no checkout principal, o `doctor` bloqueia. Numa worktree vinculada, as alterações são aceitas, porque o trabalho fica isolado:

```bash
git worktree add ../meu-projeto-t1
cd ../meu-projeto-t1 && firespecs doctor
```
