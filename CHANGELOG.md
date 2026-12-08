# Changelog

Mudanças de cada versão do FireSpecs. As versões seguem [SemVer](https://semver.org/lang/pt-BR/).

## 0.2.0 — 2026-12-08

### Novo

- `firespecs plan approve <plano>`: aprova um plano `AWAITING APPROVAL`, mudando só a linha `Status:`.
- `firespecs plan delete [--force] <plano>`: apaga o arquivo do plano, sem commit. Recusa quando o git não conseguiria recuperá-lo ou há ticket `IN PROGRESS`; lista quem cita o plano e mostra como restaurar.
- `firespecs ticket approve | move | unapprove <plano> <T#>`: fila de execução na seção `## Fila`, sem deixar um ticket passar à frente de um bloqueador que não está `COMPLETE`.
- Painel Plans do Herdr (`herdr/mods/firespecs-plans`):
  - selo `AWAITING APPROVAL` clicável, com confirmação, que aprova em segundo plano;
  - modo opcional que envia a aprovação ao agente da space (`herdr/install.sh --approve-target agent`);
  - botões por ticket para aprovar, reordenar (↑ ↓) e tirar da fila;
  - lixeira para apagar o plano, com o selo `APAGADO LOCALMENTE` até o push.
- `AGENTS.md`: regra da fila de execução.

### Mudou

- `firespecs metrics` grava `## Métricas` depois de `## Fila`, quando houver.

## 0.1.0 — 2026-12-08

- Fase 1: `firespecs init`, `firespecs doctor`, configuração `firespecs.toml`, códigos de saída e CI.
- Métricas por ticket: `firespecs metrics start | stop | record | show`, com estimativa de custo pelos logs do Claude Code.
- Painel Plans do Herdr com métricas por ticket e total do plano.
