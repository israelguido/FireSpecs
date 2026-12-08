# Fluxo de tickets

Cada fase tem um plano em `docs/plans/<slug>.plan.md`. Um ticket só começa com aprovação explícita e só fecha com todos os critérios de aceitação (ACs) verificados.

## Estados

```text
TO-DO ──(atribuído e dependências COMPLETE)──> IN PROGRESS ──(todos os ACs verificados)──> COMPLETE (evidência)
                                                   │
                                                   └──(não dá para seguir)──> BLOCKED (motivo) ──(destravado)──> IN PROGRESS
```

| Status | Quando usar |
| --- | --- |
| `TO-DO` | Ainda não começou |
| `IN PROGRESS` | Ticket atribuído, dependências atendidas, trabalho iniciado |
| `BLOCKED (motivo)` | Não é possível seguir; o motivo diz o que destrava |
| `COMPLETE (evidência)` | Todos os ACs verificados; comandos e resultados registrados |

## Passo a passo

1. **Aprovar o plano.** O `Status:` do plano passa de `AWAITING APPROVAL` para `APPROVED <data>`. Aprovar o plano não autoriza todos os tickets: cada um é iniciado quando pedido.
2. **Iniciar o ticket.** Marque `IN PROGRESS` na tabela antes de escrever código.
3. **Verificar os ACs.** Rode os comandos do ticket e, antes de entregar:
   ```bash
   cargo check --all-targets
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
4. **Registrar a evidência.** Marque `COMPLETE (...)` e adicione uma seção `### Evidência T<n>` com comandos e resultados. Teste que falhou ou não rodou não conta.
5. **CI.** Cada push roda o workflow `CI` (fmt, clippy, test). Quando o AC pede CI verde, a evidência cita a execução e o commit.

## Exemplo: Fase 1

A [Fase 1](../plans/firespecs-phase-1-foundation.plan.md) terminou em 2026-12-08 com 4/4 tickets. Cada seção "Evidência T<n>" mostra o formato.

## Próximo: Fase 2

O plano da Fase 2 (`docs/plans/firespecs-phase-2-execution-loop.plan.md`) foi aprovado em 2026-12-08; nenhum ticket começou. Ele traz `firespecs run T<n>` com a engine mock, quality gate, histórico em SQLite e `firespecs status`. Com ele, o FireSpecs passa a atualizar a tabela de tickets sozinho.
