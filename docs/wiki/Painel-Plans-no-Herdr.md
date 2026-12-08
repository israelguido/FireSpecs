# Painel Plans no Herdr

O painel Plans é um mod do Herdr que mostra os planos de `docs/plans/*.plan.md` do repositório da space ativa: status, barra de progresso, tickets e os agentes trabalhando neles. O FireSpecs escreve os planos nesse formato; o painel só lê.

> **FireSpecs:** este repositório tem a própria versão do painel, `herdr/mods/firespecs-plans`, que também mostra as métricas de cada ticket (veja [Métricas no painel](#métricas-no-painel)). Para instalar: `herdr/install.sh` (veja abaixo).
>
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

## Métricas no painel

O FireSpecs tem uma versão do mod Plans em `herdr/mods/firespecs-plans`. É uma cópia do mod `plans`, que lê a seção `## Métricas` gravada por `firespecs metrics`.

```bash
herdr/install.sh              # layout padrão: mine-plans
herdr/install.sh outro-layout # outro layout com o painel Plans
herdr-app do layout.switch --name mine-plans
```

O script copia o mod para `~/.config/herdr-app/mods/firespecs-plans`, troca `"mod": "plans"` por `"mod": "firespecs-plans"` no layout e roda `herdr-app check`. Antes de mexer no layout, ele salva uma cópia em `<layout>.json.bak-firespecs`. Rodar de novo só atualiza o mod. Para voltar ao painel original, restaure a cópia de segurança.

No painel:

- O cartão do plano mostra uma linha **Total** com tempo, tokens e custo em pílulas.
- Cada ticket com métricas tem um botão ▸/▾ ao lado do ID que mostra ou esconde a sua linha de pílulas: tempo, tokens, custo e, por último, o commit.
- O botão do Total recolhe as métricas de todos os tickets do plano quando alguma está à mostra, e mostra todas quando estão recolhidas.
- Tempo e tokens aparecem arredondados (`2m`, `1h 02m`, `850k`, `1,2M`); o plano guarda os valores exatos. O custo é estimativa (`~$`).
- As métricas começam abertas. O que você abre ou fecha fica salvo e volta igual depois de recarregar.
- Tickets sem métricas não têm botão.

A lógica do painel tem testes que rodam sem o Herdr: `node herdr/test/panel.test.mjs` (também roda no CI).

## Aprovar um plano pelo painel

Num plano `AWAITING APPROVAL`, o selo do status é um botão:

1. Clique no selo. Ele vira **Aprovar? ✓ ✕**.
2. ✓ aprova. ✕, Esc ou 5 segundos sem resposta cancelam. Um ✓ que chega logo depois de abrir a confirmação, ou num clique duplo, é ignorado.
3. O painel roda `firespecs plan approve <plano>` em segundo plano, na raiz do checkout do plano, sem abrir terminal. O selo mostra **Aprovando…** e, em seguida, `APPROVED`.
4. Se falhar, o selo continua `AWAITING APPROVAL` e o cartão mostra **Não aprovado: <motivo>**. O ✕ da linha esconde a mensagem.

O painel procura o `firespecs` no PATH e, se não achar, usa o build mais novo entre `target/release` e `target/debug` do checkout. Para usar o painel em qualquer repositório, instale o binário com `cargo install --path .`.

A aprovação muda só a linha `Status:` do plano e não faz commit. Faça o commit seguindo o AGENTS.md. Planos de outra máquina não têm o botão.

### Mandar a aprovação ao agente

Em vez de aprovar em segundo plano, o ✓ pode pedir ao agente da space que aprove, faça o commit e o push seguindo o AGENTS.md:

```bash
herdr/install.sh --approve-target agent        # liga
herdr/install.sh --approve-target background   # volta ao padrão
herdr-app do layout.switch --name mine-plans
```

A opção grava a prop `approve_target` no bloco do painel no layout (precisa de `python3`). No modo agente:

- O ✓ envia `aprova o plano <slug> (docs/plans/<arquivo>)` com `hc send` ao líder do plano (o pai dos workers ligados a ele) ou, sem líder, ao único agente da space no repositório. O selo mostra **Enviando…** e o cartão, **Enviado a tNN: …**.
- Com nenhum candidato, ou com mais de um, o painel não envia nada e mostra o motivo.
- O `hc send` não digita num agente que está com uma pergunta ou diálogo aberto, porque o texto responderia a ela. Nesse caso o cartão mostra **Não aprovado: …**. Tente de novo quando o agente estiver livre.
- O selo muda para `APPROVED` quando o agente aprovar.

## Fila de tickets pelo painel

Num plano `APPROVED`, cada ticket `TO-DO` ou `BLOCKED` que ainda não está na fila mostra um botão **Aprovar**. Ele pede confirmação (**Aprovar T3? ✓ ✕**, com ✕, Esc ou 5 s para cancelar) e roda `firespecs ticket approve` em segundo plano.

Um ticket na fila mostra a posição (`#1`, `#2`…) e os botões:

- **↑ e ↓** movem o ticket uma posição (`firespecs ticket move`). O primeiro não tem ↑ e o último não tem ↓. A seta fica apagada quando o movimento poria um ticket à frente de um bloqueador que ainda não está `COMPLETE`. Clicar nela só explica o motivo, sem mudar nada.
- **✕** tira o ticket da fila, depois de confirmar (**Tirar T3 da fila? ✓ ✕**).

A fila e os botões se atualizam sozinhos quando o plano muda. Se o comando recusar, a fila fica igual e o cartão mostra o motivo. Nada disso faz commit. A regra de como os agentes seguem a fila está no `AGENTS.md`.

## Apagar um plano pelo painel

Cada plano com arquivo num checkout local tem uma lixeira pequena e apagada no fim da segunda linha do cartão, longe do selo de aprovar.

1. Clique na lixeira. Ela vira **Apagar <slug>? ✓ ✕**. ✕, Esc ou 5 s cancelam.
2. O ✓ roda `firespecs plan delete <plano>` em segundo plano, sem terminal e nunca com `--force`.
3. Se o comando recusar (plano nunca commitado, com mudanças não commitadas ou com ticket `IN PROGRESS`), nada é apagado. O cartão mostra o motivo e o comando com `--force` para rodar no terminal, se você quiser mesmo.
4. Apagado, o arquivo some da árvore de trabalho, sem commit. Como o painel também lê o `origin/HEAD`, o plano continua aparecendo com o selo **APAGADO LOCALMENTE** até a exclusão ser commitada e chegar ao `origin` com o push. Se o arquivo voltar (`git restore`), a marca some.
