# Plan: FireSpecs — Viabilidade no Maestri

Status: AWAITING APPROVAL 2026-12-08 (aprovação retirada a pedido do usuário; nenhum ticket iniciado)
Slug: `firespecs-maestri-feasibility`

## Objetivo

Descobrir se dá para acompanhar os planos do FireSpecs (tickets, barra de progresso
e métricas) dentro do Maestri, e entregar a melhor forma viável. O Maestri
(`~/Applications/Maestri.AppImage`) é um app Electron com canvas de terminais e
notas, com arquivos próprios de workspace e de "partitura"
(`application/x-maestri-workspace`, `application/x-maestri-partitura`). Não há,
até aqui, sinal de plugins, CLI ou API pública.

O plano é de investigação: o T1 decide o caminho, e o T3 só é feito se existir
um ponto de extensão. O T2 funciona em qualquer caso, porque o Maestri sempre
mostra terminais.

## Tickets

| # | What it delivers | Satisfies | Blocked by | Owner | Status |
| --- | --- | --- | --- | --- | --- |
| T1 | Inventário de pontos de extensão do Maestri (V-T1) | AC-T1.1–3 | — | agent | TO-DO |
| T2 | `firespecs plans watch`: painel no terminal (V-T2) | AC-T2.1–4 | — | agent | TO-DO |
| T3 | Integração nativa, se o T1 achar um caminho (V-T3) | AC-T3.1–2 | T1 | agent | TO-DO |
| T4 | Recomendação e guia de uso no Maestri (V-T4) | AC-T4.1–2 | T1, T2 | agent | TO-DO |

## T1 · Inventário de pontos de extensão

- **AC-T1.1**: Levantar, com evidência (caminho de arquivo, comando ou página consultada), se o Maestri tem: sistema de plugins ou extensões, CLI, esquema de URL, API local (socket, HTTP, MCP), formato documentado de workspace ou partitura, e como nós de nota ou de terminal são criados.
- **AC-T1.2**: A análise só lê. O AppImage é extraído numa pasta temporária fora do repositório, nada da configuração do usuário (`~/.config/maestri`) é alterado, e nenhum conteúdo de workspace do usuário vai para o relatório.
- **AC-T1.3**: O resultado é uma tabela em `docs/wiki/Maestri.md`: ponto de extensão, existe ou não, evidência e o que permitiria fazer.

## T2 · `firespecs plans watch`

- **AC-T2.1**: `firespecs plans watch [--plan <arquivo>]` mostra no terminal os planos de `docs/plans/`: status, barra de progresso por plano (`████░░ 4/6`), tickets com ícone por estado (✓ ◐ ✕ ○) e, quando houver, as métricas da seção `## Métricas`.
- **AC-T2.2**: A tela se atualiza sozinha quando um plano muda no disco (com no máximo 2 s de atraso) e sai com Ctrl-C devolvendo o terminal limpo (código 130). Com `--once`, imprime uma vez e sai com 0, para testes e scripts.
- **AC-T2.3**: Funciona em qualquer terminal (Maestri, Herdr, Orca), sem depender de nenhum deles. Sem cores quando a saída não é um terminal ou quando `NO_COLOR` está definida.
- **AC-T2.4**: Testes com `--once` e planos de fixture cobrem os quatro estados, o cálculo do progresso (só `COMPLETE` conta) e planos com e sem métricas. Evidência por captura de um nó de terminal do Maestri rodando o comando.

## T3 · Integração nativa

- **AC-T3.1**: Se o T1 encontrar um ponto de extensão, implementar o menor protótipo que mostre os planos dentro do Maestri por ele (por exemplo, gerar um workspace com um nó por plano), com captura como evidência.
- **AC-T3.2**: Se o T1 não encontrar nenhum, o T3 é encerrado como `BLOCKED (sem ponto de extensão no Maestri)`, citando a evidência do T1, e o plano registra que o caminho no Maestri é o T2.

## T4 · Recomendação e guia

- **AC-T4.1**: `docs/wiki/Maestri.md` termina com uma recomendação: o caminho escolhido, o que ele mostra, o que fica faltando em relação ao painel do Herdr e o custo de manter.
- **AC-T4.2**: O guia explica, passo a passo, como montar um canvas no Maestri com o terminal do `firespecs plans watch` ao lado dos agentes, e é linkado no README e em `docs/wiki/README.md`.

## Como usar o progresso

- O plano começa em **0/4**. T1 e T2 podem andar em paralelo; T3 depende do T1; T4 fecha o plano.
- Tickets com código Rust só fecham com `cargo check --all-targets`, `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test` passando e o CI verde no commit do ticket.

## Fora deste plano

Modificar o Maestri, contornar a licença ou o código dele, aprovar planos pelo
Maestri e suporte ao Orca (pode virar outro plano usando o mesmo `plans watch`).

## Referências

- `docs/wiki/Painel-Plans-no-Herdr.md`: o painel equivalente no Herdr.
- `docs/plans/firespecs-ticket-metrics.plan.md`: formato da seção `## Métricas`.
- [Maestri no Product Hunt](https://www.producthunt.com/products/maestri).
