# FireSpecs

FireSpecs é uma CLI em Rust para executar trabalho guiado por specs e acompanhar o progresso com evidências. Hoje o projeto está na **Fase 1 (fundação)**: prepara um projeto e verifica o ambiente, mas ainda não executa tickets.

| Comando | O que faz | Disponível |
| --- | --- | --- |
| `firespecs init` | Cria `firespecs.toml` e os modelos de spec em `.spec/init/`, sem sobrescrever nada | Sim |
| `firespecs doctor` | Verifica diretório, Git, worktree, engine, credenciais e comando de testes | Sim |
| `firespecs run T<n>` | Executa um ticket com a engine mock e grava a evidência no plano | Fase 2 |
| `firespecs status` | Mostra o progresso do plano no terminal | Fase 2 |

## Páginas

- [Como usar](Como-usar.md): instalação, primeiro uso, `firespecs.toml` e códigos de saída.
- [Painel Plans no Herdr](Painel-Plans-no-Herdr.md): como ver o andamento dos planos.
- [Fluxo de tickets](Fluxo-de-tickets.md): como um plano vai de aprovado a concluído.

Planos ativos ficam em [`docs/plans/`](../plans). As regras para agentes estão em [`AGENTS.md`](../../AGENTS.md).
