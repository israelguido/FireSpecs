# Painel Plans no Herdr

O painel Plans é um mod do Herdr que mostra os planos de `docs/plans/*.plan.md` do repositório da space ativa: status, barra de progresso, tickets e os agentes trabalhando neles. O FireSpecs escreve os planos nesse formato; o painel só lê.

> **Nesta máquina (2026-12-08):** o mod está instalado no layout `mine-plans`, uma cópia do layout `mine` com o painel Plans e um botão **Plans** na barra de abas (mod `sheet-tabs-plans`). Para voltar ao layout anterior: `herdr-app do layout.switch --name mine`. A origem do mod, [FBisca/herdr-app-mods](https://github.com/FBisca/herdr-app-mods/tree/main/plans), foi arquivada em 2026-11-12; os passos abaixo vêm da [receita do mod](https://github.com/FBisca/herdr-app-mods/blob/main/plans/RECIPE.md).

## Instalar

O mod tem quatro partes, que vão para a pasta do herdr-app (`~/.config/herdr-app`):

| Parte | Destino | Função |
| --- | --- | --- |
| `layouts/plans.json` | `layouts/` | Cópia do layout `main` com o bloco do painel Plans |
| `mods/plans` | `mods/` | O painel |
| `mods/plans-tabs` | `mods/` | Adiciona o botão Plans ao lado de Files e Changes |
| `mods/plans-files` | `mods/` | Abre o plano no painel Files pelo botão ↗ |

```bash
git clone https://github.com/FBisca/herdr-app-mods.git /tmp/herdr-app-mods
cp -r /tmp/herdr-app-mods/plans/mods/* ~/.config/herdr-app/mods/
cp /tmp/herdr-app-mods/plans/layouts/plans.json ~/.config/herdr-app/layouts/
herdr-app check ~/.config/herdr-app/mods/plans
herdr-app check ~/.config/herdr-app/mods/plans-tabs
herdr-app check ~/.config/herdr-app/mods/plans-files
herdr-app do layout.switch --name plans
```

Leia o código dos mods antes de copiar: eles rodam dentro do Herdr. O layout `plans` é uma cópia do `main`; quem usa um layout próprio (como `mine`) perde as personalizações ao trocar, até portar o bloco Plans para ele.

## Abrir

Com o layout `plans` ativo, aparece um botão **Plans** depois de **Changes** nos painéis laterais. Clicar nele abre o painel. Não há atalho de teclado documentado.

## O que o painel lê

- **Arquivos:** `docs/plans/*.plan.md` de cada worktree (`git worktree list`) e do branch padrão (`origin/HEAD`, ou `main`). Ele mostra a cópia mais avançada.
- **Cabeçalho:** a linha `Status: <PALAVRAS> <data>` é obrigatória; plano sem ela não aparece. `AWAITING APPROVAL` e `APPROVED` ganham destaque; `ARCHIVED` fica oculto.
- **Tabela:** a primeira tabela da seção `## Tickets`, com as colunas `#`, `What it delivers`, `Blocked by`, `Owner` e `Status`.
- **Status dos tickets:** `COMPLETE…` ✓, `IN PROGRESS` ◐, `BLOCKED` ✕, `TO-DO` ○ (Ready se as dependências estão completas, Waiting se não).
- **Agentes:** um terminal-agente cujo nome contém o ID do ticket (por exemplo, `t1-base`, `t4-ci`) aparece nesse ticket.
- **Atualização:** a cada 20 s, ou pelo botão ↻.

## Requisito no repositório

O painel acha o branch padrão por `origin/HEAD`. Este repositório usa `master`; se `git rev-parse --abbrev-ref origin/HEAD` falhar, rode:

```bash
git remote set-head origin --auto
```
