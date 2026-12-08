// Tests for the firespecs-plans panel logic, without Herdr: the mod's imports are replaced by
// stubs in a temporary copy. Run: node herdr/test/panel.test.mjs
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, writeFileSync, rmSync, mkdirSync, symlinkSync, existsSync, utimesSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const source = readFileSync(join(repo, "herdr/mods/firespecs-plans/main.js"), "utf8")
  .replace(/^import \{[^}]*\} from "gpui-kit";$/m, "class View {} const div = () => {}, svg = () => {};")
  .replace(/^import \{[^}]*\} from "gpui-base";$/m, "const v_flex = () => {}, h_flex = () => {};")
  .replace(/^import \{[^}]*\} from "herdr";$/m,
    "const spaces = () => [], panes = () => [], agents = () => [], terminals = () => [], exec = null, hc = null, props = () => ({}), readTextFile = null, watchFolder = null, theme = null, run = null, setShared = null;");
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

  test("only local AWAITING APPROVAL plans are approvable, in their own checkout", () => {
    const { approvable, approveTarget } = mod;
    const awaiting = { ...parsePlan(PLAN.replace("Status: APPROVED", "Status: AWAITING APPROVAL"), "x.plan.md"),
      path: "/repo-wt/docs/plans/x.plan.md", on: null };
    assert.equal(awaiting.status, "AWAITING APPROVAL");
    assert.ok(approvable(awaiting));
    assert.deepEqual(approveTarget(awaiting), { folder: "/repo-wt", file: "docs/plans/x.plan.md" });
    assert.ok(!approvable({ ...awaiting, status: "APPROVED" }));
    assert.ok(!approvable({ ...awaiting, status: "COMPLETE" }));
    assert.ok(!approvable({ ...awaiting, on: "server" }));
    assert.ok(!approvable({ ...awaiting, path: "/elsewhere/x.plan.md" }));
  });

  test("✓ ignores double clicks and clicks right after the confirmation shows", () => {
    const { confirmArmed } = mod;
    assert.equal(confirmArmed(1000, 1100, 1), false);
    assert.equal(confirmArmed(1000, 1700, 2), false);
    assert.equal(confirmArmed(1000, 1600, 1), true);
  });

  test("approving runs firespecs in the background and reports failures in one line", () => {
    const bin = join(repo, "target/debug/firespecs");
    if (!existsSync(bin)) { console.log("skip (no target/debug/firespecs; run cargo build)"); return; }
    const work = mkdtempSync(join(tmpdir(), "firespecs-approve-"));
    try {
      const plans = join(work, "docs/plans"), tools = join(work, "tools");
      mkdirSync(plans, { recursive: true }); mkdirSync(tools);
      symlinkSync(bin, join(tools, "firespecs"));
      const sh = (file, path) => {
        const r = spawnSync("sh", mod.approveArgv(file), { cwd: work, encoding: "utf8", env: { PATH: `${path}:/usr/bin:/bin` } });
        return { code: r.status, stdout: r.stdout, stderr: r.stderr };
      };
      const awaiting = PLAN.replace("Status: APPROVED 2026-12-08", "Status: AWAITING APPROVAL 2026-12-01");
      writeFileSync(join(plans, "a.plan.md"), awaiting);
      let r = sh("docs/plans/a.plan.md", tools);
      assert.equal(r.code, 0, r.stderr);
      assert.match(readFileSync(join(plans, "a.plan.md"), "utf8"), /^Status: APPROVED \d{4}-\d{2}-\d{2} \(nenhum ticket iniciado\)$/m);

      writeFileSync(join(plans, "c.plan.md"), PLAN.replace("Status: APPROVED", "Status: COMPLETE"));
      r = sh("docs/plans/c.plan.md", tools);
      assert.equal(r.code, 2);
      assert.equal(mod.approveError(r),
        "docs/plans/c.plan.md: status is `COMPLETE 2026-12-08`; only an AWAITING APPROVAL plan can be approved");

      // Names with shell characters are data, never run.
      for (const name of ["docs/plans/$(touch pwned).plan.md", "docs/plans/it's'; touch pwned; '.plan.md"]) {
        r = sh(name, tools);
        assert.equal(r.code, 2);
        assert.ok(!existsSync(join(work, "pwned")));
      }

      writeFileSync(join(plans, "b.plan.md"), awaiting);
      r = sh("docs/plans/b.plan.md", join(work, "empty"));
      assert.equal(r.code, 127);
      assert.equal(mod.approveError(r), "firespecs not found on PATH: install it with cargo install --path .");
      assert.equal(readFileSync(join(plans, "b.plan.md"), "utf8"), awaiting);

      // Without one on PATH, the newest local build wins over a stale one.
      mkdirSync(join(work, "target/release"), { recursive: true });
      mkdirSync(join(work, "target/debug"), { recursive: true });
      writeFileSync(join(work, "target/release/firespecs"), "#!/bin/sh\necho stale >&2; exit 2\n", { mode: 0o755 });
      symlinkSync(bin, join(work, "target/debug/firespecs"));
      utimesSync(join(work, "target/release/firespecs"), new Date(2020, 0, 1), new Date(2020, 0, 1));
      r = sh("docs/plans/b.plan.md", join(work, "empty"));
      assert.equal(r.code, 0, r.stderr);

      assert.equal(mod.approveError({ code: -1, stdout: "", stderr: "" }), "exit -1");
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  });

  test("agent mode is opt-in and picks one target or explains why not", () => {
    const { approveMode, approveMessage, pickApproveAgent } = mod;
    assert.equal(approveMode({}), "background");
    assert.equal(approveMode(undefined), "background");
    assert.equal(approveMode({ approve_target: "terminal" }), "background");
    assert.equal(approveMode({ approve_target: "agent" }), "agent");
    assert.equal(approveMessage({ slug: "demo", file: "demo.plan.md" }), "aprova o plano demo (docs/plans/demo.plan.md)");
    assert.deepEqual(pickApproveAgent(["t9"], ["t1", "t2"]), { address: "t9" });
    assert.match(pickApproveAgent(["t8", "t9"], []).error, /mais de um líder no plano \(t8, t9\)/);
    assert.deepEqual(pickApproveAgent([], ["t29"]), { address: "t29" });
    assert.match(pickApproveAgent([], ["t1", "t2"]).error, /mais de um agente no repositório \(t1, t2\)/);
    assert.equal(pickApproveAgent([], []).error, "nenhum agente desta space no repositório");
    // hc's JSON errors become one readable line.
    assert.equal(mod.approveError({ code: 3, stdout: "", stderr: '{"error":{"hint":"see `hc ls --all`","kind":"not_found","message":"no terminal \\"t9\\""}}' }),
      'no terminal "t9": see `hc ls --all`');
    assert.equal(mod.approveError({ code: 1, stdout: '{"error":{"hint":"typing would answer its dialog"}}', stderr: "" }),
      "typing would answer its dialog");
  });

  test("a ## Fila section (firespecs ticket approve) does not change what the panel reads", () => {
    const plain = parsePlan(PLAN, "x.plan.md");
    const queued = PLAN.replace(/(\| T\d+ [^\n]*\n)(\n## )/, "$1\n## Fila\n\n1. T2 — aprovado 2026-12-08\n$2");
    assert.notEqual(queued, PLAN);
    const withFila = parsePlan(queued, "x.plan.md");
    const view = (p) => JSON.stringify([p.title, p.status, p.tickets.map((t) => [t.id, t.state, t.status])]);
    assert.equal(view(withFila), view(plain));
  });

  test("the queue is read in order and decides each ticket's controls", () => {
    const { parseQueue, queueable, queueSpot } = mod;
    assert.deepEqual(parseQueue(["## Tickets", "", "## Fila", "", "1. T3 — aprovado 2026-12-08\r", "2. T1 — aprovado x", "", "## Métricas", "1. T9"]), ["T3", "T1"]);
    assert.deepEqual(parseQueue(["## Tickets"]), []);
    const text = PLAN.replace(/(\| T3 [^\n]*\n)/, "$1| T4 | d | - | T3 | agent | BLOCKED (x) |\n| T5 | e | - | - | agent | IN PROGRESS |\n")
      .replace("\n## Métricas", "\n## Fila\n\n1. T3 — aprovado 2026-12-08\n\n## Métricas");
    const plan = { ...parsePlan(text, "x.plan.md"), path: "/r/docs/plans/x.plan.md", on: null };
    assert.deepEqual(plan.queue, ["T3"]);
    const tk = (id) => plan.tickets.find((k) => k.id === id);
    assert.equal(queueable(plan, tk("T3")), false, "already queued");
    assert.equal(queueable(plan, tk("T4")), true, "BLOCKED can be queued");
    assert.equal(queueable(plan, tk("T5")), false, "IN PROGRESS cannot");
    assert.equal(queueable(plan, tk("T1")), false, "COMPLETE cannot");
    assert.equal(queueable({ ...plan, status: "AWAITING APPROVAL" }, tk("T4")), false);
    assert.equal(queueable({ ...plan, on: "server" }, tk("T4")), false);
    assert.deepEqual(queueSpot(["T3", "T4", "T6"], "T3"), { pos: 1, up: false, down: true, upBlocked: null, downBlocked: null });
    assert.deepEqual(queueSpot(["T3", "T4", "T6"], "T4"), { pos: 2, up: true, down: true, upBlocked: null, downBlocked: null });
    assert.deepEqual(queueSpot(["T3", "T4", "T6"], "T6"), { pos: 3, up: true, down: false, upBlocked: null, downBlocked: null });
    assert.equal(queueSpot(["T3"], "T4"), null);
    // T4 is blocked by T3 (TO-DO): T4 can't go up past T3, nor T3 down past T4.
    const deps = [{ id: "T3", blockedBy: "-", state: "ready" }, { id: "T4", blockedBy: "T3", state: "waiting" }, { id: "T6", blockedBy: "", state: "ready" }];
    const s4 = queueSpot(["T3", "T4", "T6"], "T4", deps), s3 = queueSpot(["T3", "T4", "T6"], "T3", deps);
    assert.equal(s4.upBlocked, "T4 depende de T3, que ainda não está COMPLETE; T3 precisa vir antes");
    assert.equal(s4.downBlocked, null);
    assert.equal(s3.downBlocked, "T4 depende de T3, que ainda não está COMPLETE; T3 precisa vir antes");
    assert.equal(queueSpot(["T3", "T4"], "T4", [{ ...deps[0], state: "complete" }, deps[1]]).upBlocked, null, "a COMPLETE blocker doesn't hold anything back");
    assert.equal(mod.queueRefusal("T4 cannot come before T3: T4 is blocked by T3, which is TO-DO. To change the dependency, edit `Blocked by` in the plan (with approval)"),
      "T4 depende de T3 (TO-DO); T3 precisa vir antes");
    assert.equal(mod.queueRefusal("position 9 is outside the queue (1 to 2)"), "position 9 is outside the queue (1 to 2)");
  });

  test("ticket buttons run firespecs ticket approve, move and unapprove", () => {
    const bin = join(repo, "target/debug/firespecs");
    if (!existsSync(bin)) { console.log("skip (no target/debug/firespecs; run cargo build)"); return; }
    const work = mkdtempSync(join(tmpdir(), "firespecs-queue-"));
    try {
      mkdirSync(join(work, "docs/plans"), { recursive: true }); mkdirSync(join(work, "tools"));
      symlinkSync(bin, join(work, "tools/firespecs"));
      const file = "docs/plans/q.plan.md";
      const plan = PLAN.replace(/(\| T3 [^\n]*\n)/, "$1| T4 | d | - | T3 | agent | TO-DO |\n");
      writeFileSync(join(work, file), plan);
      const run = (...a) => {
        const r = spawnSync("sh", mod.ticketArgv(...a), { cwd: work, encoding: "utf8", env: { PATH: `${join(work, "tools")}:/usr/bin:/bin` } });
        return { code: r.status, stdout: r.stdout, stderr: r.stderr };
      };
      const queue = () => mod.parseQueue(readFileSync(join(work, file), "utf8").split("\n"));
      assert.equal(run("approve", file, "T3").code, 0);
      assert.equal(run("approve", file, "T4").code, 0);
      assert.deepEqual(queue(), ["T3", "T4"]);
      const refused = run("move", file, "T4", 1);
      assert.equal(refused.code, 2);
      assert.equal(mod.approveError(refused),
        "T4 cannot come before T3: T4 is blocked by T3, which is TO-DO. To change the dependency, edit `Blocked by` in the plan (with approval)");
      assert.deepEqual(queue(), ["T3", "T4"]);
      assert.equal(run("unapprove", file, "T3").code, 0);
      assert.equal(run("approve", file, "T3").code, 0);
      assert.deepEqual(queue(), ["T3", "T4"], "a blocker approved later goes before its dependent");
      assert.equal(run("unapprove", file, "T4").code, 0);
      assert.equal(run("unapprove", file, "T3").code, 0);
      assert.equal(readFileSync(join(work, file), "utf8"), plan);
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  });

  test("trash: who can be deleted, the deleted-locally mark and refusals in Portuguese", () => {
    const { deletable, goneLocally, pruneDeleted, deleteRefusal } = mod;
    const plan = { key: "k", file: "x.plan.md", path: "/r/docs/plans/x.plan.md", on: null, local: true };
    assert.equal(deletable(plan), true);
    assert.equal(deletable({ ...plan, on: "server" }), false);
    assert.equal(deletable({ ...plan, local: false }), false, "only on origin/HEAD: nothing to delete here");
    assert.equal(goneLocally({ ...plan, local: false }, { k: true }), true);
    assert.equal(goneLocally({ ...plan, local: false }, {}), false, "not deleted from the panel");
    assert.equal(goneLocally(plan, { k: true }), false, "the file came back");
    assert.deepEqual(pruneDeleted({ k: true, gone: true, back: true },
      [{ key: "k", local: false }, { key: "back", local: true }]), { k: true });
    assert.equal(deleteRefusal("docs/plans/x.plan.md: not deleted: it has uncommitted changes, which git could not restore; ticket T6 is IN PROGRESS. To delete it anyway, run `firespecs plan delete --force docs/plans/x.plan.md` in a terminal"),
      "Não apagado: tem mudanças não commitadas, que o git não teria como recuperar; o ticket T6 está IN PROGRESS. Para apagar mesmo assim, rode no terminal: firespecs plan delete --force docs/plans/x.plan.md");
    assert.equal(deleteRefusal("docs/plans/x.md: not a plan file"), "Não apagado: docs/plans/x.md: not a plan file");
  });

  test("the trash button runs firespecs plan delete without --force", () => {
    const bin = join(repo, "target/debug/firespecs");
    if (!existsSync(bin)) { console.log("skip (no target/debug/firespecs; run cargo build)"); return; }
    const work = mkdtempSync(join(tmpdir(), "firespecs-delete-"));
    try {
      const env = { PATH: `${join(work, "tools")}:/usr/bin:/bin`, GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: "/dev/null",
        GIT_AUTHOR_NAME: "T", GIT_AUTHOR_EMAIL: "t@example.invalid", GIT_COMMITTER_NAME: "T", GIT_COMMITTER_EMAIL: "t@example.invalid" };
      mkdirSync(join(work, "docs/plans"), { recursive: true }); mkdirSync(join(work, "tools"));
      symlinkSync(bin, join(work, "tools/firespecs"));
      writeFileSync(join(work, "docs/plans/a.plan.md"), PLAN);
      writeFileSync(join(work, "docs/plans/b.plan.md"), PLAN);
      for (const args of [["init", "-q"], ["add", "."], ["commit", "-qm", "init"]]) spawnSync("git", args, { cwd: work, env });
      const run = (file) => {
        const r = spawnSync("sh", mod.deleteArgv(file), { cwd: work, encoding: "utf8", env });
        return { code: r.status, stdout: r.stdout, stderr: r.stderr };
      };
      assert.ok(!mod.deleteArgv("x").includes("--force"));
      let r = run("docs/plans/a.plan.md");
      assert.equal(r.code, 0, r.stderr);
      assert.ok(!existsSync(join(work, "docs/plans/a.plan.md")));
      writeFileSync(join(work, "docs/plans/b.plan.md"), PLAN + "\nedited\n");
      r = run("docs/plans/b.plan.md");
      assert.equal(r.code, 2);
      assert.match(mod.deleteRefusal(mod.approveError(r)), /^Não apagado: tem mudanças não commitadas.*rode no terminal: firespecs plan delete --force docs\/plans\/b\.plan\.md$/);
      assert.ok(existsSync(join(work, "docs/plans/b.plan.md")));
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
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
