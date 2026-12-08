// Tests for the firespecs-plans panel logic, without Herdr: the mod's imports are replaced by
// stubs in a temporary copy. Run: node herdr/test/panel.test.mjs
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const source = readFileSync(join(repo, "herdr/mods/firespecs-plans/main.js"), "utf8")
  .replace(/^import \{[^}]*\} from "gpui-kit";$/m, "class View {} const div = () => {}, svg = () => {};")
  .replace(/^import \{[^}]*\} from "gpui-base";$/m, "const v_flex = () => {}, h_flex = () => {};")
  .replace(/^import \{[^}]*\} from "herdr";$/m,
    "const spaces = () => [], panes = () => [], agents = () => [], terminals = () => [], exec = null, readTextFile = null, watchFolder = null, theme = null, run = null, setShared = null;");
assert.ok(!/from "(gpui-kit|gpui-base|herdr)"/.test(source), "an import was not stubbed");

const dir = mkdtempSync(join(tmpdir(), "firespecs-panel-"));
const store = {};
globalThis.localStorage = { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } };
let passed = 0;
const test = (name, f) => { f(); passed++; console.log(`ok   ${name}`); };
try {
  writeFileSync(join(dir, "main.mjs"), source);
  const mod = await import(pathToFileURL(join(dir, "main.mjs")).href);
  const { parsePlan, metricsTotal, roundTime, roundTokens, default: Plans } = mod;
  const fixture = (n) => readFileSync(join(repo, "tests/fixtures/plans", n), "utf8");

  const PLAN = `# Plan: x\n\nStatus: APPROVED 2026-12-08\n\n## Tickets\n\n| # | What it delivers | Satisfies | Blocked by | Owner | Status |\n| --- | --- | --- | --- | --- | --- |\n| T1 | a | - | - | agent | COMPLETE (x) |\n| T2 | b | - | - | agent | COMPLETE (y) |\n| T3 | c | - | - | agent | TO-DO |\n\n## Métricas\n\n| # | Tempo | Tokens | Custo (USD) | Commit |\n| --- | --- | --- | --- | --- |\n| T1 | 0h 59m 30s | 999.999 | ~$0.95 | abc1234 |\n| T2 | 0h 00m 31s | 1 | ~$0.10 | def5678 |\n`;

  test("metrics are read per ticket; tickets and states match a plan without them", () => {
    const w = parsePlan(fixture("with_metrics.plan.md"), "w"), n = parsePlan(fixture("no_metrics.plan.md"), "n");
    assert.deepEqual(w.tickets.map((t) => [t.id, t.state]), n.tickets.map((t) => [t.id, t.state]));
    assert.equal(w.tickets[0].metrics.time, "1h 02m 03s");
    assert.equal(w.tickets[1].metrics, null);
    assert.ok(n.tickets.every((t) => t.metrics === null));
    assert.equal(metricsTotal(n.tickets), null);
  });

  test("CRLF plans read the same", () => {
    const lf = parsePlan(fixture("with_metrics.plan.md"), "a");
    const crlf = parsePlan(fixture("with_metrics.plan.md").replace(/\n/g, "\r\n"), "b");
    assert.deepEqual(crlf.tickets.map((t) => t.metrics?.time ?? null), lf.tickets.map((t) => t.metrics?.time ?? null));
  });

  test("plan total sums time, tokens and cost; ? when any cost is unknown", () => {
    const t = metricsTotal(parsePlan(PLAN, "p").tickets);
    assert.deepEqual([t.time, t.tokens, t.cost, t.secs, t.count], ["1h 00m 01s", "1.000.000", "~$1.05", 3601, 1000000]);
    assert.equal(metricsTotal(parsePlan(PLAN.replace("~$0.10", "?"), "q").tickets).cost, "?");
  });

  test("malformed rows are skipped", () => {
    assert.equal(parsePlan(PLAN.replace("0h 00m 31s", "31 s"), "b").tickets[1].metrics, null);
    assert.equal(parsePlan(PLAN.replace("| 999.999 |", "| 999999 |"), "b").tickets[0].metrics, null);
  });

  test("time and tokens are rounded for the panel", () => {
    for (const [i, o] of [[0, "0s"], [59, "59s"], [60, "1m"], [89, "1m"], [90, "2m"], [3569, "59m"], [3570, "1h 00m"], [3723, "1h 02m"]])
      assert.equal(roundTime(i), o, `time ${i}`);
    for (const [i, o] of [[999, "999"], [1000, "1k"], [1500, "2k"], [999_499, "999k"], [999_500, "1,0M"], [1_234_567, "1,2M"], [12_345_678, "12,3M"]])
      assert.equal(roundTokens(i), o, `tokens ${i}`);
  });

  test("arrows fold per ticket and per plan, shown by default, and the state persists", () => {
    const plan = { ...parsePlan(PLAN, "p"), key: "K" };
    const view = Object.create(Plans.prototype);
    view.metricsOpen = {};
    view.open = {};
    const cx = { notify() {} };
    const shown = () => plan.tickets.filter((t) => t.metrics).map((t) => view.ticketMetricsOpen(plan, t.id));
    assert.deepEqual(shown(), [true, true]);
    view.toggleTicketMetrics(plan, "T1", cx);
    assert.deepEqual(shown(), [false, true]);
    view.togglePlanMetrics(plan, true, cx);     // some open: fold all
    assert.deepEqual(shown(), [false, false]);
    view.togglePlanMetrics(plan, true, cx);     // none open: show all
    assert.deepEqual(shown(), [true, true]);
    view.togglePlanMetrics(plan, false, cx);    // folded card: open it and show all, never fold
    assert.deepEqual(shown(), [true, true]);
    assert.equal(view.open.K, true);
    assert.equal(JSON.parse(localStorage.getItem("open")).K, true);
    view.toggleTicketMetrics(plan, "T2", cx);
    const reloaded = Object.create(Plans.prototype);
    reloaded.metricsOpen = JSON.parse(localStorage.getItem("metrics"));
    assert.deepEqual(plan.tickets.filter((t) => t.metrics).map((t) => reloaded.ticketMetricsOpen(plan, t.id)), [true, false]);
  });

  test("every plan in docs/plans parses", () => {
    for (const f of ["firespecs-phase-1-foundation", "firespecs-ticket-metrics", "firespecs-herdr-approve-button"]) {
      const p = parsePlan(readFileSync(join(repo, "docs/plans", `${f}.plan.md`), "utf8"), f);
      assert.ok(p.tickets.length > 0 && p.status !== "NO STATUS", f);
    }
  });
} finally {
  rmSync(dir, { recursive: true, force: true });
}
console.log(`${passed} passed`);
