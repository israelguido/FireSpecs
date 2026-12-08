# AGENTS.md — FireSpecs

## Projeto e fontes

FireSpecs é uma CLI/TUI em Rust para executar trabalho guiado por specs e acompanhar o progresso com evidências. O binário planejado é `firespecs` e a configuração planejada é `firespecs.toml`. Documentos legados podem usar o nome FireLoop; não faça uma renomeação geral durante um ticket não relacionado.

Antes de editar:
1. Leia o plano ativo em `docs/plans/`. Para a Fase 1, use `docs/plans/firespecs-phase-1-foundation.plan.md`.
2. Consulte `.spec/init/project-description.md`, `.spec/init/project-phases.md` e as outras specs que existirem e forem relevantes ao ticket. As specs definem o produto; a tabela do plano registra o andamento. Se houver conflito que mude o resultado esperado, aponte a divergência e peça uma decisão.
3. Rode `git status --short` e confira a branch. Preserve alterações existentes. Se houver sobreposição com o seu ticket, pare antes de escrever nos mesmos arquivos.

## Escopo e ordem de execução

- Trabalhe apenas nos tickets explicitamente atribuídos pelo usuário ou pelo coordenador dentro do escopo aprovado. Um plano visível no Herdr, ou um ticket liberado por dependência, não é autorização para começar. Não abra novos agentes nem avance para o próximo ticket por conta própria.
- **Fila de execução (`## Fila`).** Um plano `APPROVED` pode ter uma seção `## Fila`, gravada por `firespecs ticket approve`, `move` e `unapprove` (ou pelos botões do painel). Ticket na fila conta como ticket atribuído pelo usuário. Comece só o **primeiro da fila cujos bloqueadores (`Blocked by`) estão `COMPLETE`**, e nenhum outro. Ao começar, rode `firespecs ticket unapprove <plano> <T#>` para tirá-lo da fila e marque-o `IN PROGRESS` na tabela. Um ticket por vez: o seguinte da fila só começa depois que o atual for entregue. Sem `## Fila`, vale a atribuição por mensagem. Não reordene nem edite a fila por conta própria.
- Na Fase 1: **T1** prepara crate, CLI e erros; **T2** implementa TOML tipado e `init`; **T3** implementa `doctor` e fixtures; **T4** configura o CI. T1 vem antes de T2 e T4; T2 vem antes de T3.
- T4 pode rodar em paralelo com T2 ou T3 após T1, desde que o coordenador tenha separado os arquivos. Use branch/worktree por agente quando houver trabalho paralelo. Combine quem possui arquivos compartilhados, especialmente `Cargo.toml`, `Cargo.lock` e o plano.
- A Fase 1 não inclui SQLite, adaptadores reais de IA, execução de agentes, orquestração ou dashboard próprio.

## Andamento no Herdr

O painel Plans lê a seção `## Tickets` do Markdown. Preserve os IDs (`T1`, `T2`, etc.), cabeçalhos da tabela e dependências. Não altere o layout do Herdr para atualizar o progresso.

- **`TO-DO`**: ainda não começou.
- **`IN PROGRESS`**: ticket atribuído, dependências atendidas e trabalho iniciado.
- **`BLOCKED (motivo)`**: não é possível cumprir o próximo passo; diga o que falta para destravar.
- **`COMPLETE (evidência)`**: todos os critérios de aceitação do ticket foram verificados. Registre os comandos e resultados ou a evidência exigida pelo plano. Teste que falhou, não rodou ou ficou sem resultado não conta como aprovado.

Em sessão única, o agente designado pode atualizar o plano. Em paralelo, só o coordenador escreve no plano principal; os demais enviam suas evidências para ele. O status geral só muda para `APPROVED` quando houver aprovação explícita para iniciar. Isso não autoriza outros tickets. A barra conta tickets registrados como concluídos, não horas gastas nem estimativas do agente.

## Rust, testes e segurança operacional

- Use um crate com binário e biblioteca na Fase 1. Mantenha parsing da CLI separado da lógica que pode ser testada. Código, identificadores e mensagens da CLI em inglês; documentação pode ser em português.
- Faça mudanças pequenas e relacionadas ao ticket. Versione `Cargo.lock` e evite dependências novas que o trabalho não exige.
- `init` não sobrescreve arquivos existentes. `doctor` informa a checagem que falhou sem mostrar segredos. Valide com fixtures e diretórios temporários, sem depender de contas ou APIs pagas.
- Rode primeiro os testes do ticket. Conforme aplicável, antes da entrega, execute na raiz:

```bash
cargo check --all-targets
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- Respeite os critérios do ticket. Quando o aceite exigir CI verde, confirme o resultado para o commit avaliado; testes locais não substituem essa evidência.
- Não faça push, publicação, reset, clean, alteração de permissões ou instalação global sem autorização explícita. Não use credenciais reais em fixtures nem as coloque em logs, código ou diffs. Preserve o trabalho parcial em caso de falha.

## Entrega de cada ticket

Informe: **ticket e status**, arquivos alterados, critérios cobertos, comandos rodados com resultado e bloqueios pendentes. Se algum critério não foi verificado, diga qual e por quê. Não dê o ticket como concluído nem inicie outro para contornar a falha.
