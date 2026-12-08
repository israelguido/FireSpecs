// FireSpecs fork of the `plans` mod from FBisca/herdr-app-mods (plans/mods/plans), whose owner
// is also this repository's owner. Changes: the `## Métricas` section of each plan (time, tokens,
// estimated cost, commit per ticket), plan totals, and arrows to collapse them, remembered
// across reloads; and an approve button on AWAITING APPROVAL plans that runs
// `firespecs plan approve` in the background after a confirmation (no terminal); and per-ticket
// approval into the plan's execution queue (## Fila), with ↑ ↓ ✕ to reorder it or take a ticket out;
// and a trash button that runs `firespecs plan delete` (never --force) after a confirmation. Installed by herdr/install.sh.
//
// Plans board: the /start-planning plans (docs/plans/*.plan.md) of the shown space's repo,
// with each Status and Tickets table, and the Herdr agents working on them. Follows the active
// space. ↗ opens the plan in the Files panel (the plans-files mod, through shared "plans.reveal").
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { spaces, panes, agents, terminals, exec, hc, props, readTextFile, watchFolder, theme, run, setShared } from "herdr";

const PLANS_DIR = "docs/plans";
const RESCAN_MS = 20000;

// ---- parsing ---------------------------------------------------------------

const cells = (line) => line.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());

function ticketState(raw) {
  const s = raw.toUpperCase();
  if (/^(COMPLETE|DONE)/.test(s)) return "complete";
  if (/^IN[ -]?PROGRESS/.test(s)) return "progress";
  if (/^BLOCKED/.test(s)) return "blocked";
  return "todo";
}

// A TO-DO ticket is ready when every ticket in its Blocked by is complete, else waiting.
function settle(tickets) {
  const done = new Set(tickets.filter((t) => t.state === "complete").map((t) => t.id));
  for (const t of tickets) {
    t.waitingOn = (t.blockedBy.match(/T\d+/g) ?? []).filter((b) => !done.has(b));
    if (t.state === "todo" || t.state === "ready" || t.state === "waiting") t.state = t.waitingOn.length ? "waiting" : "ready";
  }
}

// Copies of one plan on different branches: the lead marks IN PROGRESS on the ticket's branch
// while the default branch only learns COMPLETE. Each ticket takes its furthest state.
const RANK = { complete: 3, progress: 2, blocked: 1 };
function mergeTickets(best, copies) {
  for (const t of best.tickets) for (const c of copies) {
    const o = c.tickets.find((k) => k.id === t.id);
    if (o && (RANK[o.state] ?? 0) > (RANK[t.state] ?? 0)) Object.assign(t, { status: o.status, label: o.label, detail: o.detail, state: o.state });
  }
  // Metrics are written once per ticket; take them from any copy that has them.
  for (const t of best.tickets) if (!t.metrics) t.metrics = copies.map((c) => c.tickets.find((k) => k.id === t.id)?.metrics).find(Boolean) ?? null;
  settle(best.tickets);
  return best;
}

// ---- metrics (## Métricas, written by `firespecs metrics`) -----------------

const METRICS_HEAD = ["#", "tempo", "tokens", "custo (usd)", "commit"];

// Ticket id -> { time, tokens, cost, commit, secs, count, cents }. Rows that don't parse are
// skipped; `firespecs` reports them, the panel only shows what it can read.
export function parseMetrics(lines) {
  const out = new Map();
  const start = lines.findIndex((l) => /^##\s+M[ée]tricas\s*$/i.test(l.trim()));
  if (start < 0) return out;
  let head = null;
  for (let i = start + 1; i < lines.length && !/^##\s/.test(lines[i]); i++) {
    if (!lines[i].trim().startsWith("|")) { if (head) break; continue; }
    const row = cells(lines[i]);
    if (!head) { head = row.map((c) => c.toLowerCase()); if (head.join("|") !== METRICS_HEAD.join("|")) return out; continue; }
    if (row.every((c) => /^:?-+:?$/.test(c))) continue;
    const [id, time, tokens, cost, commit] = row;
    const t = /^(\d+)h (\d{2})m (\d{2})s$/.exec(time ?? "");
    const n = /^\d{1,3}(\.\d{3})*$/.test(tokens ?? "") ? Number(tokens.replace(/\./g, "")) : NaN;
    const c = /^~\$(\d+)\.(\d{2})$/.exec(cost ?? "");
    if (!/^T\d+$/.test(id ?? "") || !t || Number.isNaN(n) || !(c || cost === "?")) continue;
    out.set(id, { time, tokens, cost, commit: commit ?? "",
      secs: Number(t[1]) * 3600 + Number(t[2]) * 60 + Number(t[3]), count: n,
      cents: c ? Number(c[1]) * 100 + Number(c[2]) : null });
  }
  return out;
}

const fmtTime = (s) => `${Math.floor(s / 3600)}h ${String(Math.floor(s / 60) % 60).padStart(2, "0")}m ${String(s % 60).padStart(2, "0")}s`;
const fmtTokens = (n) => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ".");
const fmtCost = (cents) => cents == null ? "?" : `~$${Math.floor(cents / 100)}.${String(cents % 100).padStart(2, "0")}`;

// Plan total over the tickets that have metrics; cost is "?" when any row's is.
export function metricsTotal(tickets) {
  const rows = tickets.map((t) => t.metrics).filter(Boolean);
  if (!rows.length) return null;
  const unknown = rows.some((m) => m.cents == null);
  const secs = rows.reduce((a, m) => a + m.secs, 0), count = rows.reduce((a, m) => a + m.count, 0);
  return { time: fmtTime(secs), tokens: fmtTokens(count), secs, count,
    cost: fmtCost(unknown ? null : rows.reduce((a, m) => a + m.cents, 0)) };
}

// Rounded for the panel (the plan keeps the exact values): 45s, 2m, 1h 02m.
export function roundTime(secs) {
  if (secs < 60) return `${secs}s`;
  const mins = Math.round(secs / 60);
  if (mins < 60) return `${mins}m`;
  return `${Math.floor(mins / 60)}h ${String(mins % 60).padStart(2, "0")}m`;
}

// 950, 12k, 1,2M (Brazilian decimal comma, like the plan's 1.234.567).
export function roundTokens(n) {
  if (n < 1000) return String(n);
  if (n < 999_500) return `${Math.round(n / 1000)}k`;
  return `${(n / 1_000_000).toFixed(1).replace(".", ",")}M`;
}

export function parsePlan(text, file) {
  const lines = text.split("\n");
  const title = (lines.find((l) => /^# /.test(l)) ?? "").replace(/^#\s+(Plan:\s*)?/, "").trim() || file;
  const st = /Status:\s*([A-Z][A-Z -]*[A-Z])\.?(?:\s+(\d{4}-\d{2}-\d{2}))?/.exec(text);
  const tickets = [];
  const start = lines.findIndex((l) => /^##\s+Tickets\b/i.test(l));
  if (start >= 0) {
    let head = null;
    for (let i = start + 1; i < lines.length && !/^##\s/.test(lines[i]); i++) {
      if (!lines[i].trim().startsWith("|")) { if (head && tickets.length) break; continue; }
      const row = cells(lines[i]);
      if (!head) { head = row.map((c) => c.toLowerCase()); continue; }
      if (row.every((c) => /^:?-+:?$/.test(c))) continue;
      const col = (re) => { const k = head.findIndex((h) => re.test(h)); return k >= 0 ? row[k] ?? "" : ""; };
      const status = col(/^status/);
      const word = /^(COMPLETE|DONE|IN[ -]?PROGRESS|BLOCKED|TO-?DO)\b/i.exec(status)?.[0] ?? status;
      tickets.push({
        id: col(/^#|^id$|^ticket/), what: col(/^what|deliver|title/), satisfies: col(/^satisf/),
        blockedBy: col(/^blocked/), owner: col(/^owner/), paths: col(/^paths?/),
        status, label: word.toUpperCase(), detail: status.slice(word.length).trim().replace(/^\((.*)\)$/s, "$1"),
        state: ticketState(status),
      });
    }
  }
  const metrics = parseMetrics(lines.map((l) => l.replace(/\r$/, "")));
  for (const t of tickets) t.metrics = metrics.get(t.id) ?? null;
  settle(tickets);
  return {
    file, title, tickets,
    status: st?.[1] ?? "NO STATUS", statusDate: st?.[2] ?? null,
    date: /^(\d{4}-\d{2}-\d{2})/.exec(file)?.[1] ?? null,
    slug: /Slug:\s*`([^`]+)`/.exec(text)?.[1] ?? file.replace(/^\d{4}-\d{2}-\d{2}-|\.plan\.md$/g, ""),
    queue: parseQueue(lines),
  };
}

// ---- discovery -------------------------------------------------------------

async function repoRoot(folder, on) {
  // The main checkout, so a plan seen from several worktrees shows once.
  const r = await exec("git", ["rev-parse", "--path-format=absolute", "--git-common-dir", "--show-toplevel"], { cwd: folder, on }).catch(() => null);
  if (r?.code !== 0) return null;
  const [common, top] = r.stdout.trim().split("\n");
  return common?.endsWith("/.git") ? common.slice(0, -5) : top || null;
}

// Every copy of every plan: each worktree's docs/plans (a plan often lives only on the branches
// the work happens on) and the default branch's tree. One line per copy: "<mtime>\t<file>\t<source>",
// source being an absolute path or "git:<ref>".
const LIST_SCRIPT = `
cd "$1" || exit 0
git worktree list --porcelain 2>/dev/null | sed -n 's/^worktree //p' | while IFS= read -r w; do
  for f in "$w"/${PLANS_DIR}/*.plan.md; do
    [ -f "$f" ] || continue
    m=$(stat -c %Y "$f" 2>/dev/null || stat -f %m "$f" 2>/dev/null)
    printf '%s\\t%s\\t%s\\n' "$m" "\${f##*/}" "$f"
  done
done
ref=$(git symbolic-ref -q --short refs/remotes/origin/HEAD 2>/dev/null || echo main)
git ls-tree --name-only "$ref" -- ${PLANS_DIR}/ 2>/dev/null | grep '\\.plan\\.md$' | while IFS= read -r f; do
  printf '0\\t%s\\tgit:%s\\n' "\${f##*/}" "$ref"
done`;

async function listPlans(root, on) {
  const r = await exec("sh", ["-c", LIST_SCRIPT, "plans", root], { on }).catch(() => null);
  const copies = new Map();   // file -> [{ mtime, source }]
  for (const line of r?.stdout.split("\n") ?? []) {
    const [mtime, file, source] = line.split("\t");
    if (!file || !source) continue;
    if (!copies.has(file)) copies.set(file, []);
    copies.get(file).push({ mtime: Number(mtime) || 0, source });
  }
  return copies;
}

async function readCopy(root, on, file, source) {
  if (!source.startsWith("git:")) return readTextFile(source, { on }).catch(() => null);
  const r = await exec("git", ["show", `${source.slice(4)}:${PLANS_DIR}/${file}`], { cwd: root, on }).catch(() => null);
  return r?.code === 0 ? r.stdout : null;
}

// Ticket states only move forward, so the most advanced copy is the current one (file times
// aren't: checking out an old branch gives an old plan a new time).
const STAGE = { "AWAITING APPROVAL": 1, APPROVED: 2, ARCHIVED: 3 };
const advance = (p) => [STAGE[p.status] ?? 0, p.tickets.filter((k) => k.state === "complete").length,
  p.tickets.length, p.tickets.filter((k) => k.state === "progress").length, p.mtime];
const ahead = (a, b) => { const x = advance(a), y = advance(b); for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i] > y[i]; return false; };

// The shown space's folders: its start folder and its panes' live folders.
function candidates(space) {
  const out = new Map();
  if (!space) return [];
  const add = (folder) => { if (folder) out.set(folder, { folder, on: space.machine ?? null }); };
  add(space.folder);
  const tabs = new Set((space.tabs ?? []).map((t) => t.id));
  for (const p of panes()) if (p.cwd && tabs.has(p.tab)) add(p.cwd);
  return [...out.values()];
}
const activeSpace = () => spaces().find((s) => s.active) ?? null;

// ---- look ------------------------------------------------------------------

const ORDER = { "AWAITING APPROVAL": 0, APPROVED: 1, ARCHIVED: 8, "NO STATUS": 9 };
// Shown by default: everything with a Status line except ARCHIVED.
const inactive = (plan) => plan.status === "ARCHIVED" || plan.status === "NO STATUS";
function planTone(status, t) {
  if (status === "AWAITING APPROVAL") return t.blocked;
  if (status === "APPROVED") return t.working;
  return t.dim;
}
function ticketLook(state, t) {
  switch (state) {
    case "complete": return { glyph: "✓", color: t.ansi2, word: "Complete" };
    case "progress": return { glyph: "◐", color: t.working, word: "In progress", frames: ["◐", "◓", "◑", "◒"] };
    case "blocked": return { glyph: "✕", color: t.blocked, word: "Blocked" };
    case "ready": return { glyph: "○", color: t.foreground, word: "Ready" };
    default: return { glyph: "○", color: t.dim, word: "Waiting" };
  }
}
const TICKET_IN_NAME = /(?:^|[^a-z0-9])t(\d+)[a-z]?(?=$|[^a-z0-9])/i;
const isHuman = (owner) => owner && !/^(agent|agents|claude|codex|ai)$/i.test(owner);

// ---- approval ----------------------------------------------------------------

const CONFIRM_MS = 5000;
// A ✓ that appears under the pointer can catch the rest of a double click on the badge.
const CONFIRM_ARM_MS = 600;
export const confirmArmed = (shownAt, now, clickCount) => clickCount <= 1 && now - shownAt >= CONFIRM_ARM_MS;

// Runs firespecs in the background (no terminal), in the plan's checkout, with "$@" as its
// arguments: data, never code. firespecs comes from PATH, else the newest of the checkout's
// release and debug builds.
export const RUN_SH = `bin=
if command -v firespecs >/dev/null 2>&1; then bin=firespecs
else
  for b in target/release/firespecs target/debug/firespecs; do
    if [ -x "$b" ] && { [ -z "$bin" ] || [ "$b" -nt "$bin" ]; }; then bin=$b; fi
  done
fi
if [ -z "$bin" ]; then
  echo "firespecs not found on PATH: install it with cargo install --path ." >&2
  exit 127
fi
exec "$bin" "$@"`;

// The argv exec() gets for approving `file` (relative to the checkout).
export const approveArgv = (file) => ["-c", RUN_SH, "firespecs", "plan", "approve", file];

// The argv for `firespecs ticket <action> <file> <id> [--to <n>]`.
export const ticketArgv = (action, file, id, to) =>
  ["-c", RUN_SH, "firespecs", "ticket", action, file, id, ...(to ? ["--to", String(to)] : [])];

// The plan's execution queue (## Fila, written by `firespecs ticket`): ticket ids in order.
export function parseQueue(lines) {
  const start = lines.findIndex((l) => /^##\s+Fila\s*$/i.test(l.replace(/\r$/, "")));
  if (start < 0) return [];
  const out = [];
  for (let i = start + 1; i < lines.length && !/^##\s/.test(lines[i]); i++) {
    const m = /^\s*\d+\.\s+(T\d+)\b/.exec(lines[i]);
    if (m && !out.includes(m[1])) out.push(m[1]);
  }
  return out;
}

// A ticket the panel can queue: TO-DO or BLOCKED, not queued yet, in a local APPROVED plan.
export const queueable = (plan, tk) => plan.status === "APPROVED" && !plan.on && Boolean(approveTarget(plan))
  && /^(TO-?DO|BLOCKED)$/.test(tk.label) && !(plan.queue ?? []).includes(tk.id);

// Where a queued ticket stands and which moves it has: no ↑ at the top, no ↓ at the bottom.
// A move that would put a ticket before a blocker that isn't COMPLETE comes with the reason
// (upBlocked / downBlocked), so the panel never offers it.
export function queueSpot(queue, id, tickets = []) {
  const i = queue.indexOf(id);
  if (i < 0) return null;
  const tk = (k) => tickets.find((x) => x.id === k);
  const needs = (a, b) => (tk(a)?.blockedBy.match(/T\d+/g) ?? []).includes(b) && tk(b)?.state !== "complete";
  const why = (a, b) => `${a} depende de ${b}, que ainda não está COMPLETE; ${b} precisa vir antes`;
  const up = i > 0, down = i < queue.length - 1;
  return {
    pos: i + 1, up, down,
    upBlocked: up && needs(id, queue[i - 1]) ? why(id, queue[i - 1]) : null,
    downBlocked: down && needs(queue[i + 1], id) ? why(queue[i + 1], id) : null,
  };
}

// firespecs' refusal of a move, in the panel's words.
export function queueRefusal(message) {
  const m = /^(T\d+) cannot come before (T\d+): \S+ is blocked by \S+, which is ([^.]+)\./.exec(message);
  return m ? `${m[1]} depende de ${m[2]} (${m[3]}); ${m[2]} precisa vir antes` : message;
}

// One short line for the card when approving failed: the command's own message, without the
// "error: invalid usage or configuration: " prefix firespecs puts on it.
export function approveError(result) {
  const text = `${result?.stderr ?? ""}\n${result?.stdout ?? ""}`;
  const line = text.split("\n").map((l) => l.trim()).find(Boolean) ?? `exit ${result?.code}`;
  // hc reports errors as {"error":{"message","hint","kind"}}.
  if (line.startsWith("{")) {
    try {
      const e = JSON.parse(line).error;
      if (e?.message || e?.hint) return [e.message, e.hint].filter(Boolean).join(": ");
    } catch { /* not JSON after all */ }
  }
  return line.replace(/^error:\s*(invalid usage or configuration:\s*)?/, "");
}

// The checkout a plan copy lives in and its path there: <checkout>/docs/plans/<file>.
export function approveTarget(plan) {
  const suffix = `/${PLANS_DIR}/${plan.file}`;
  if (!plan.path.endsWith(suffix)) return null;
  return { folder: plan.path.slice(0, -suffix.length), file: `${PLANS_DIR}/${plan.file}` };
}

// Where the ✓ goes: "background" (default) runs firespecs here; "agent" asks the space's agent,
// which approves, commits and pushes following AGENTS.md. Set with the layout prop approve_target.
export const approveMode = (p) => (p?.approve_target === "agent" ? "agent" : "background");

export const approveMessage = (plan) => `aprova o plano ${plan.slug} (${PLANS_DIR}/${plan.file})`;

// The agent that gets the message: the plan's lead (the parent of its workers) or, with no lead,
// the only agent of the space working in the repository. Anything else is refused with a reason.
export function pickApproveAgent(leads, repoAgents) {
  const names = (xs) => xs.join(", ");
  if (leads.length === 1) return { address: leads[0] };
  if (leads.length > 1) return { error: `mais de um líder no plano (${names(leads)}); não sei a quem enviar` };
  if (repoAgents.length === 1) return { address: repoAgents[0] };
  if (repoAgents.length > 1) return { error: `mais de um agente no repositório (${names(repoAgents)}); não sei a quem enviar` };
  return { error: "nenhum agente desta space no repositório" };
}

// ---- delete (firespecs plan delete, never --force) ---------------------------

export const deleteArgv = (file) => ["-c", RUN_SH, "firespecs", "plan", "delete", file];

// Plans the trash button can delete: local ones that still have a file in some checkout.
export const deletable = (plan) => !plan.on && Boolean(approveTarget(plan)) && plan.local !== false;

// Deleted from the panel but still on origin/HEAD, which the panel also reads: shown as such
// until the deletion is pushed (or the file comes back).
export const goneLocally = (plan, deleted) => Boolean(deleted?.[plan.key]) && plan.local === false;

// Marks to keep: plans still listed and still without a local file.
export function pruneDeleted(deleted, plans) {
  const out = {};
  for (const p of plans) if (deleted[p.key] && p.local === false) out[p.key] = true;
  return out;
}

const DELETE_REASONS = [
  [/it was never committed, so git could not restore it/, "nunca foi commitado, e o git não teria como recuperá-lo"],
  [/it has uncommitted changes, which git could not restore/, "tem mudanças não commitadas, que o git não teria como recuperar"],
  [/it is not in a git repository, so it could not be restored/, "não está num repositório git, então não teria volta"],
  [/ticket (.+) is IN PROGRESS/, "o ticket $1 está IN PROGRESS"],
];

// firespecs' refusal to delete, in the panel's words, with the terminal command to force it.
export function deleteRefusal(message) {
  const m = /^(.+?): not deleted: (.+?)\. To delete it anyway, run `([^`]+)` in a terminal/.exec(message);
  if (!m) return `Não apagado: ${message}`;
  const reasons = m[2].split("; ").map((r) => DELETE_REASONS.reduce((s, [re, pt]) => s.replace(re, pt), r));
  return `Não apagado: ${reasons.join("; ")}. Para apagar mesmo assim, rode no terminal: ${m[3]}`;
}

// Only local plans that wait for approval can be approved from the panel.
export const approvable = (plan) => plan.status === "AWAITING APPROVAL" && !plan.on && Boolean(approveTarget(plan));

// ---- board -----------------------------------------------------------------

export default class Plans extends View {
  init(p, cx) {
    this.repos = [];            // [{ root, on, name, plans: [...] }]
    this.loading = true;
    this.showArchived = localStorage.getItem("archived") === "1";
    this.open = JSON.parse(localStorage.getItem("open") ?? "{}");   // plan key -> bool
    this.openTicket = null;
    // Metrics shown or folded: plan key and "<plan key>#<ticket>" -> bool. Shown by default.
    this.metricsOpen = JSON.parse(localStorage.getItem("metrics") ?? "{}");
    this.confirming = null;          // plan key showing "Aprovar? ✓ ✕"
    this.confirmTask = null;
    this.confirmKeys = cx.focus_handle();
    this.approving = new Set();      // plan keys with firespecs running
    this.approveErrors = {};         // plan key -> last failure, until dismissed or retried
    this.approveNotes = {};          // plan key -> "sent to tNN", until dismissed or the plan is approved
    this.crewByPlan = new Map();     // plan key -> its crew, from the last render
    this.deleted = JSON.parse(localStorage.getItem("deleted") ?? "{}");   // plan key -> deleted here
    this.rootCache = new Map();
    this.cwdRoot = new Map();     // agent cwd -> repo root (null: not a repo)
    this.watched = new Set();
    this.scan(cx);
    cx.timer.every(RESCAN_MS, (cx) => this.scan(cx));
  }

  scan(cx) {
    if (this.scanning) { this.again = true; return; }
    this.scanning = true;
    const space = activeSpace(), spaceId = space?.id ?? null;
    this.scannedSpace = spaceId;
    cx.spawn(async (cx) => {
      try {
        const roots = new Map();
        for (const { folder, on } of candidates(space)) {
          const k = `${on ?? ""}\u0000${folder}`;
          if (!this.rootCache.has(k)) this.rootCache.set(k, await repoRoot(folder, on));
          const root = this.rootCache.get(k);
          if (root) roots.set(`${on ?? ""}\u0000${root}`, { root, on });
        }
        const repos = [];
        for (const { root, on } of roots.values()) {
          const copies = await listPlans(root, on);
          if (!copies.size) continue;
          const plans = [];
          for (const [f, list] of copies) {
            let best = null; const all = [];
            for (const { mtime, source } of list) {
              const text = await readCopy(root, on, f, source);
              if (text == null) continue;
              const plan = { ...parsePlan(text, f), mtime, source, on, key: `${on ?? ""}:${root}/${f}`,
                path: source.startsWith("git:") ? `${root}/${PLANS_DIR}/${f}` : source };
              all.push(plan);
              if (!best || ahead(plan, best)) best = plan;
              if (!on && !source.startsWith("git:")) this.watch(source.slice(0, source.lastIndexOf("/")), cx);
            }
            if (best) best.local = all.some((c) => !c.source.startsWith("git:"));
            if (best) plans.push(best.status === "ARCHIVED" ? best : mergeTickets(best, all));
          }
          plans.sort((a, b) => (ORDER[a.status] ?? 5) - (ORDER[b.status] ?? 5) || (b.date ?? "").localeCompare(a.date ?? "") || a.file.localeCompare(b.file));
          repos.push({ root, on, name: (on ? `${on}:` : "") + root.split("/").pop(), plans });
        }
        repos.sort((a, b) => a.name.localeCompare(b.name));
        if (activeSpace()?.id !== spaceId) { this.again = true; return; }
        this.repos = repos; this.error = null; this.spaceName = space?.name ?? null;
        const kept = pruneDeleted(this.deleted, repos.flatMap((r) => r.plans));
        if (Object.keys(kept).length !== Object.keys(this.deleted).length) {
          this.deleted = kept;
          localStorage.setItem("deleted", JSON.stringify(kept));
        }
      } catch (e) { this.error = String(e); }
      finally {
        this.loading = false; this.scanning = false; cx.notify();
        if (this.again) { this.again = false; this.scan(cx); }
      }
    });
  }

  watch(dir, cx) {
    if (this.watched.has(dir)) return;
    this.watched.add(dir);
    cx.spawn(async (cx) => {
      try { for (;;) { await watchFolder(dir); this.scan(cx); } }
      catch { this.watched.delete(dir); }
    });
  }

  toggle(key, def, cx) {
    this.open[key] = !(this.open[key] ?? def);
    localStorage.setItem("open", JSON.stringify(this.open));
    cx.notify();
  }

  // -- metrics --

  ticketMetricsOpen(plan, id) {
    return this.metricsOpen[`${plan.key}#${id}`] ?? this.metricsOpen[plan.key] ?? true;
  }

  saveMetricsOpen(cx) {
    localStorage.setItem("metrics", JSON.stringify(this.metricsOpen));
    cx.notify();
  }

  toggleTicketMetrics(plan, id, cx) {
    this.metricsOpen[`${plan.key}#${id}`] = !this.ticketMetricsOpen(plan, id);
    this.saveMetricsOpen(cx);
  }

  // The plan arrow folds every ticket's metrics when any is shown, else shows them all.
  anyMetricsOpen(plan) {
    return plan.tickets.some((tk) => tk.metrics && this.ticketMetricsOpen(plan, tk.id));
  }

  // On a folded card nothing is visible, so the button opens the card and shows every ticket's
  // metrics instead of folding what can't be seen.
  togglePlanMetrics(plan, cardOpen, cx) {
    const show = !cardOpen || !this.anyMetricsOpen(plan);
    for (const k of Object.keys(this.metricsOpen)) if (k.startsWith(`${plan.key}#`)) delete this.metricsOpen[k];
    this.metricsOpen[plan.key] = show;
    if (!cardOpen) {
      this.open[plan.key] = true;
      localStorage.setItem("open", JSON.stringify(this.open));
    }
    this.saveMetricsOpen(cx);
  }

  pill(text, t) {
    return div().flex_none().px(6).rounded(4).bg(t.raised).text_size(11).text_color(t.muted).child(text);
  }

  // Time, tokens and cost as pills; the commit after them, dimmed.
  metricsPills(secs, count, cost, t) {
    return [this.pill(roundTime(secs), t), this.pill(`${roundTokens(count)} tokens`, t), this.pill(cost, t)];
  }

  metricsLine(m, t) {
    return h_flex().gap(4).items_center()
      .children(this.metricsPills(m.secs, m.count, m.cost, t))
      .when(Boolean(m.commit), (el) => el.child(div().pl(4).text_size(11).text_color(t.dim).child(m.commit)));
  }

  // The ▸/▾ button that folds metrics; a wide target so a click doesn't land on the row.
  metricsArrow(id, open, t, onClick) {
    return div().id(id).w(20).h(18).flex_none().flex().items_center().justify_center().rounded(4)
      .text_size(12).text_color(t.muted).bg(t.raised).cursor_pointer()
      .hover((s) => s.bg(t.hover).text_color(t.foreground))
      .on_click((_e, cx) => { cx.stop_propagation(); onClick(cx); })
      .child(open ? "▾" : "▸");
  }

  // -- approval --

  // Show the "… ✓ ✕" confirmation for `key` (a plan, or plan#ticket#action); one at a time.
  ask(key, cx) {
    this.confirmTask?.cancel();
    this.confirming = key;
    this.confirmShownAt = Date.now();
    this.confirmKeys.focus();
    this.confirmTask = cx.timer.after(CONFIRM_MS, (cx) => { if (this.confirming === key) this.cancelApproval(cx); });
    cx.notify();
  }

  cancelApproval(cx) {
    this.confirmTask?.cancel();
    this.confirmTask = null;
    this.confirming = null;
    cx.notify();
  }

  // The live agents a plan's approval could go to: its leads, and the top-level agents of the
  // active space whose folder is in the plan's checkout.
  approveCandidates(plan, folder) {
    const space = activeSpace()?.id ?? null;
    const local = agents().filter((a) => !String(a.address).includes("/") && a.space === space);
    const byAddress = new Map(terminals().map((x) => [x.address, x]));
    const live = new Set(local.map((a) => a.address));
    const leads = [...(this.crewByPlan.get(plan.key)?.leads ?? [])].filter((a) => live.has(a)).sort();
    const repoAgents = local.map((a) => byAddress.get(a.address)).filter((x) => x && !x.parent && x.cwd
      && (this.cwdRoot.get(x.cwd) === folder || x.cwd === folder || x.cwd.startsWith(`${folder}/`)))
      .map((x) => x.address).sort();
    return { leads, repoAgents };
  }

  approve(plan, cx) {
    const target = approveTarget(plan);
    this.cancelApproval(cx);
    if (!target || this.approving.has(plan.key)) return;
    delete this.approveErrors[plan.key];
    delete this.approveNotes[plan.key];
    if (approveMode(props()) === "agent") return this.sendApproval(plan, target, cx);
    this.approving.add(plan.key);
    cx.notify();
    cx.spawn(async (cx) => {
      const r = await exec("sh", approveArgv(target.file), { cwd: target.folder, timeout: 30000 })
        .catch((e) => ({ code: -1, stdout: "", stderr: String(e?.message ?? e) }));
      this.approving.delete(plan.key);
      if (r.code !== 0) this.approveErrors[plan.key] = `Não aprovado: ${approveError(r)}`;
      this.scan(cx);
      cx.notify();
    });
  }

  // `firespecs ticket <action>` on one ticket, in the background; a refusal shows on the card.
  runTicket(plan, tk, action, to, cx) {
    const target = approveTarget(plan), key = `${plan.key}#${tk.id}`;
    this.cancelApproval(cx);
    if (!target || this.approving.has(key)) return;
    delete this.approveErrors[plan.key];
    this.approving.add(key);
    cx.notify();
    cx.spawn(async (cx) => {
      const r = await exec("sh", ticketArgv(action, target.file, tk.id, to), { cwd: target.folder, timeout: 30000 })
        .catch((e) => ({ code: -1, stdout: "", stderr: String(e?.message ?? e) }));
      this.approving.delete(key);
      if (r.code !== 0) this.approveErrors[plan.key] = `Fila não mudou: ${queueRefusal(approveError(r))}`;
      this.scan(cx);
      cx.notify();
    });
  }

  sendApproval(plan, target, cx) {
    const pick = pickApproveAgent(...Object.values(this.approveCandidates(plan, target.folder)));
    if (pick.error) { this.approveErrors[plan.key] = `Não aprovado: ${pick.error}`; cx.notify(); return; }
    this.approving.add(plan.key);
    cx.notify();
    cx.spawn(async (cx) => {
      const r = await hc(["send", pick.address, approveMessage(plan)])
        .catch((e) => ({ code: -1, stdout: "", stderr: String(e?.message ?? e) }));
      this.approving.delete(plan.key);
      if (r.code !== 0) this.approveErrors[plan.key] = `Não aprovado: envio a ${pick.address} falhou: ${approveError(r)}`;
      else this.approveNotes[plan.key] = `Enviado a ${pick.address}: "${approveMessage(plan)}". O agente aprova, faz commit e push.`;
      cx.notify();
    });
  }

  approveErrorLine(plan, t) {
    const error = this.approveErrors[plan.key];
    const note = plan.status === "AWAITING APPROVAL" ? this.approveNotes[plan.key] : null;
    if (!error && !note) return null;
    return h_flex().id(`approve-err-${plan.key}`).pl(18).pt(4).gap(6).items_center().text_size(11)
      .child(div().flex_1().min_w(0).whitespace_normal().text_color(error ? t.blocked : t.dim).child(error ?? note))
      .child(div().id(`approve-err-x-${plan.key}`).flex_none().px(4).rounded(4).cursor_pointer().text_color(t.dim)
        .hover((s) => s.bg(t.hover).text_color(t.foreground))
        .on_click((_e, cx) => { cx.stop_propagation(); delete this.approveErrors[plan.key]; delete this.approveNotes[plan.key]; cx.notify(); })
        .child("✕"));
  }

  statusBadge(plan, tone, t) {
    const badge = div().flex_none().px(6).py(1).rounded(4).text_size(10).font_semibold().border_1().border_color(tone).text_color(tone);
    if (goneLocally(plan, this.deleted)) return badge.border_color(t.border).text_color(t.dim).child("APAGADO LOCALMENTE");
    if (!approvable(plan)) return badge.child(plan.status);
    if (this.approving.has(plan.key)) return badge.text_color(t.dim).child(approveMode(props()) === "agent" ? "Enviando…" : "Aprovando…");
    if (this.confirming !== plan.key) {
      return badge.id(`approve-${plan.key}`).cursor_pointer().hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => { cx.stop_propagation(); this.ask(plan.key, cx); })
        .child(plan.status);
    }
    return this.confirmBox(plan.key, "Aprovar?", tone, t, (cx) => this.approve(plan, cx));
  }

  // "<question> ✓ ✕": ✓ runs onYes (not on a double click or right after showing); ✕ and Esc cancel.
  confirmBox(key, question, tone, t, onYes) {
    const button = (id, label, color, onClick) => div().id(id).flex_none().px(6).rounded(4).cursor_pointer()
      .text_color(color).font_semibold().hover((s) => s.bg(t.hover))
      .on_click((e, cx) => { cx.stop_propagation(); onClick(e, cx); })
      .child(label);
    return h_flex().id(`ask-${key}`).flex_none().gap(2).px(4).py(1).rounded(4).items_center()
      .text_size(11).border_1().border_color(tone).text_color(t.foreground)
      .track_focus(this.confirmKeys)
      .on_key_down((e, cx) => { if (e.key === "escape") { cx.stop_propagation(); this.cancelApproval(cx); } })
      .on_click((_e, cx) => cx.stop_propagation())
      .child(div().px(2).child(question))
      .child(button(`yes-${key}`, "✓", t.ansi2, (e, cx) => {
        if (confirmArmed(this.confirmShownAt, Date.now(), e.click_count)) onYes(cx);
      }))
      .child(button(`no-${key}`, "✕", t.blocked, (_e, cx) => this.cancelApproval(cx)));
  }

  // `firespecs plan delete` (never --force), in the background; a refusal shows on the card.
  runDelete(plan, cx) {
    const target = approveTarget(plan), key = `${plan.key}#delete`;
    this.cancelApproval(cx);
    if (!target || this.approving.has(key)) return;
    delete this.approveErrors[plan.key];
    this.approving.add(key);
    cx.notify();
    cx.spawn(async (cx) => {
      const r = await exec("sh", deleteArgv(target.file), { cwd: target.folder, timeout: 30000 })
        .catch((e) => ({ code: -1, stdout: "", stderr: String(e?.message ?? e) }));
      this.approving.delete(key);
      if (r.code === 0) {
        this.deleted[plan.key] = true;
        localStorage.setItem("deleted", JSON.stringify(this.deleted));
      } else this.approveErrors[plan.key] = deleteRefusal(approveError(r));
      this.scan(cx);
      cx.notify();
    });
  }

  // The trash button, on the summary line, away from the approve badge.
  trashButton(plan, t) {
    const key = `${plan.key}#delete`;
    if (!deletable(plan) || goneLocally(plan, this.deleted)) return null;
    if (this.approving.has(key)) return div().flex_none().text_size(11).text_color(t.dim).child("Apagando…");
    if (this.confirming === key) return this.confirmBox(key, `Apagar ${plan.slug}?`, t.blocked, t, (cx) => this.runDelete(plan, cx));
    return div().id(`trash-${plan.key}`).flex_none().p(2).rounded(4).cursor_pointer().text_color(t.border)
      .hover((s) => s.bg(t.hover).text_color(t.blocked))
      .on_click((_e, cx) => { cx.stop_propagation(); this.ask(key, cx); })
      .child(svg("mods/firespecs-plans/trash.svg").size(12));
  }

  // A ticket's queue controls: "Aprovar" when it can be queued; "#n ↑ ↓ ✕" when it is queued.
  ticketControls(plan, tk, t) {
    const key = `${plan.key}#${tk.id}`;
    if (!approveTarget(plan) || plan.on || goneLocally(plan, this.deleted)) return null;
    if (this.approving.has(key)) return div().flex_none().px(6).text_size(11).text_color(t.dim).child("…");
    if (this.confirming === `${key}#approve`)
      return this.confirmBox(`${key}#approve`, `Aprovar ${tk.id}?`, t.ansi2, t, (cx) => this.runTicket(plan, tk, "approve", null, cx));
    if (this.confirming === `${key}#unapprove`)
      return this.confirmBox(`${key}#unapprove`, `Tirar ${tk.id} da fila?`, t.blocked, t, (cx) => this.runTicket(plan, tk, "unapprove", null, cx));
    const small = (id, label, color, onClick) => div().id(id).flex_none().px(5).rounded(4).text_size(11).cursor_pointer()
      .bg(t.raised).text_color(color).hover((s) => s.bg(t.hover).text_color(t.foreground))
      .on_click((_e, cx) => { cx.stop_propagation(); onClick(cx); })
      .child(label);
    // An arrow that would break a dependency is dim and only explains why.
    const arrow = (id, label, blocked, to) => blocked
      ? div().id(id).flex_none().px(5).rounded(4).text_size(11).bg(t.raised).text_color(t.border).cursor_pointer()
        .on_click((_e, cx) => { cx.stop_propagation(); this.approveErrors[plan.key] = `Não dá para mover ${tk.id}: ${blocked}`; cx.notify(); })
        .child(label)
      : small(id, label, t.muted, (cx) => this.runTicket(plan, tk, "move", to, cx));
    const spot = queueSpot(plan.queue ?? [], tk.id, plan.tickets);
    if (spot) {
      const moves = plan.status === "APPROVED";
      return h_flex().flex_none().gap(2).items_center()
        .child(div().flex_none().px(5).rounded(4).text_size(11).font_semibold().border_1().border_color(t.ansi2).text_color(t.ansi2)
          .child(`#${spot.pos}`))
        .when(moves && spot.up, (el) => el.child(arrow(`up-${key}`, "↑", spot.upBlocked, spot.pos - 1)))
        .when(moves && spot.down, (el) => el.child(arrow(`down-${key}`, "↓", spot.downBlocked, spot.pos + 1)))
        .child(small(`out-${key}`, "✕", t.muted, (cx) => this.ask(`${key}#unapprove`, cx)));
    }
    if (queueable(plan, tk)) return small(`queue-${key}`, "Aprovar", t.muted, (cx) => this.ask(`${key}#approve`, cx));
    return null;
  }

  openInFiles(plan) {
    setShared("plans.reveal", { path: plan.path, at: Date.now() });
    run("layout.select", { stack: "panel-body", child: "files" });
    run("layout.show", { id: "panel" });
  }

  // -- agents --

  // Live local agents, and the repo each one's folder belongs to (worktrees count as the repo).
  liveAgents(cx) {
    const all = terminals().filter((x) => x.state === "live" && x.cwd && !String(x.address).includes("/") && (x.agent || x.status));
    const missing = [...new Set(all.map((x) => x.cwd).filter((c) => !this.cwdRoot.has(c)))];
    if (missing.length && !this.resolving) {
      this.resolving = true;
      cx.spawn(async (cx) => {
        try { for (const c of missing) this.cwdRoot.set(c, await repoRoot(c, null)); }
        finally { this.resolving = false; cx.notify(); }
      });
    }
    return all;
  }

  // Workers go to the ticket their name carries (t4-mcp, existence-t13b), in the plan where that
  // ticket is in progress; others to the repo's only plan with a ticket in progress. Their lead
  // (the terminal that started them) goes with them.
  attribute(repo, live) {
    if (repo.on) return { byPlan: new Map(), loose: [] };
    const workers = live.filter((x) => x.parent && this.cwdRoot.get(x.cwd) === repo.root);
    const active = repo.plans.filter((p) => !inactive(p));
    const running = active.filter((p) => p.tickets.some((k) => k.state === "progress"));
    const byPlan = new Map(), loose = [];
    const slot = (p) => { if (!byPlan.has(p.key)) byPlan.set(p.key, { leads: new Set(), tickets: new Map(), plan: [] }); return byPlan.get(p.key); };
    for (const w of workers) {
      const m = TICKET_IN_NAME.exec(w.name ?? ""), id = m ? `T${Number(m[1])}` : null;
      const has = id ? active.filter((p) => p.tickets.some((k) => k.id === id)) : [];
      const plan = has.find((p) => p.tickets.find((k) => k.id === id).state === "progress") ?? has[0]
        ?? (running.length === 1 ? running[0] : null);
      if (!plan) { loose.push(w); continue; }
      const s = slot(plan);
      if (has.includes(plan)) { if (!s.tickets.has(id)) s.tickets.set(id, []); s.tickets.get(id).push(w); }
      else s.plan.push(w);
      s.leads.add(w.parent);
    }
    return { byPlan, loose };
  }

  agentChip(term, label, t) {
    const color = { working: t.working, blocked: t.blocked, done: t.done, idle: t.idle }[term.status] ?? t.unknown;
    const dot = div().w(6).h(6).rounded(3).flex_none().bg(color);
    const pane = agents().find((a) => a.address === term.address)?.pane;
    return h_flex().id(`ag-${term.address}`).flex_none().gap(5).px(6).py(1).rounded(5).items_center().text_size(11)
      .bg(t.raised).text_color(t.muted).cursor_pointer().hover((s) => s.bg(t.hover).text_color(t.foreground))
      .on_click((_e, cx) => { cx.stop_propagation(); pane ? run("pane.focus", { pane }) : run("terminal.peek", { terminal: term.address }); })
      .child(term.status === "working" ? dot.loop("opacity", { from: 0.3, to: 1, period: 1200 }) : dot)
      .child(label);
  }

  agentName(term) {
    const a = agents().find((x) => x.address === term.address);
    return term.name || a?.tab_name || a?.title || term.agent || term.address;
  }

  agentRow(list, t, prefix) {
    return h_flex().flex_wrap().gap(4).items_center()
      .when(Boolean(prefix), (el) => el.child(div().text_size(11).text_color(t.dim).mr(2).child(prefix)))
      .children(list.map(([term, label]) => this.agentChip(term, label, t)));
  }

  // -- pieces --

  progress(plan, t) {
    if (!plan.tickets.length) return div();
    return h_flex().h(4).gap(2).mt(6).children(plan.tickets.map((tk, i) =>
      div().id(`seg-${plan.key}-${i}`).flex_1().h(4).rounded(2).bg(ticketLook(tk.state, t).color)
        .when(tk.state === "waiting" || tk.state === "ready", (el) => el.opacity(0.35))));
  }

  ticketRow(plan, tk, t, crew) {
    const look = ticketLook(tk.state, t), key = `${plan.key}#${tk.id}`, open = this.openTicket === key;
    const human = isHuman(tk.owner), needsYou = human && tk.state === "ready";
    const glyph = div().w(14).flex_none().text_color(look.color).child(look.glyph);
    const m = tk.metrics, mOpen = Boolean(m) && this.ticketMetricsOpen(plan, tk.id);
    const controls = this.ticketControls(plan, tk, t);
    const arrow = m
      ? this.metricsArrow(`mx-${key}`, mOpen, t, (cx) => this.toggleTicketMetrics(plan, tk.id, cx))
      : div().w(20).flex_none();
    return v_flex().id(`tk-${key}`).px(8).py(4).rounded(6).cursor_pointer()
      .hover((s) => s.bg(t.hover)).when(open, (el) => el.bg(t.raised))
      .on_click((_e, cx) => { this.openTicket = open ? null : key; cx.notify(); })
      .child(h_flex().gap(8).items_center()
        .child(look.frames ? glyph.frames(look.frames, 220) : glyph)
        .child(arrow)
        .child(div().w(26).flex_none().text_size(12).text_color(t.muted).child(tk.id))
        .child(div().flex_1().min_w(0).truncate()
          .text_color(tk.state === "complete" || tk.state === "waiting" ? t.muted : t.foreground).child(tk.what.replace(/`/g, "")))
        .when(crew.length > 0 && !open, (el) => el.children(crew.map((w) => this.agentChip(w, this.agentName(w), t))))
        .when(Boolean(controls), (el) => el.child(controls))
        .when(human, (el) => el.child(div().flex_none().px(6).rounded(4).text_size(11)
          .bg(needsYou ? t.blocked : t.raised).text_color(needsYou ? t.background : t.muted).child(tk.owner))))
      .when(mOpen, (el) => el.child(div().pl(68).pt(2).child(this.metricsLine(m, t))))
      .when(open, (el) => el.child(v_flex().pl(68).pt(4).pb(2).gap(3).text_size(12).text_color(t.muted)
        .child(div().whitespace_normal().text_color(t.foreground).child(tk.what.replace(/`/g, "")))
        .child(h_flex().gap(6).child(div().text_color(look.color).font_semibold().child(look.word))
          .when(tk.state === "waiting", (el) => el.child(div().child(`on ${tk.waitingOn.join(", ")}`))))
        .when(Boolean(tk.detail), (el) => el.child(div().whitespace_normal().child(tk.detail)))
        .when(Boolean(tk.satisfies), (el) => el.child(div().child(`Satisfies ${tk.satisfies}`)))
        .when(Boolean(tk.blockedBy) && tk.blockedBy !== "none", (el) => el.child(div().child(`Blocked by ${tk.blockedBy}`)))
        .when(Boolean(tk.owner), (el) => el.child(div().child(`Owner ${tk.owner}`)))
        .when(crew.length > 0, (el) => el.child(this.agentRow(crew.map((w) => [w, this.agentName(w)]), t, "Agents")))));
  }

  planCard(plan, t, crew) {
    const archived = inactive(plan), open = this.open[plan.key] ?? !archived;
    const n = (s) => plan.tickets.filter((x) => x.state === s).length;
    const done = n("complete"), prog = n("progress"), total = plan.tickets.length;
    const tone = planTone(plan.status, t);
    const totals = metricsTotal(plan.tickets);
    const trash = this.trashButton(plan, t);
    const summary = [plan.date, total ? `${done}/${total} done` : "no tickets",
      prog ? `${prog} in progress` : null, n("blocked") ? `${n("blocked")} blocked` : null].filter(Boolean).join(" · ");
    return v_flex().id(`plan-${plan.key}`).flex_none().p(10).gap(2).rounded(8).border_1().border_color(t.border)
      .bg(archived ? t.background : t.surface)
      .child(h_flex().id(`plan-head-${plan.key}`).gap(8).items_center().cursor_pointer()
        .on_click((_e, cx) => this.toggle(plan.key, !archived, cx))
        .child(div().w(10).flex_none().text_size(10).text_color(t.dim).child(open ? "▾" : "▸"))
        .child(div().flex_1().min_w(0).truncate().font_semibold().text_color(archived ? t.muted : t.foreground).child(plan.title))
        .child(this.statusBadge(plan, tone, t))
        .child(div().id(`plan-open-${plan.key}`).flex_none().px(4).rounded(4).text_color(t.dim).cursor_pointer()
          .hover((s) => s.bg(t.hover).text_color(t.foreground))
          .on_click((_e, cx) => { cx.stop_propagation(); this.openInFiles(plan); })
          .child("↗")))
      .child(h_flex().pl(18).gap(6).items_center()
        .child(div().flex_1().min_w(0).text_size(11).text_color(t.dim).truncate()
          .child(goneLocally(plan, this.deleted) ? "apagado localmente; some do painel quando a exclusão chegar ao origin (push)" : summary))
        .when(Boolean(trash), (el) => el.child(trash)))
      .when(Boolean(this.approveErrors[plan.key] || (plan.status === "AWAITING APPROVAL" && this.approveNotes[plan.key])), (el) => el.child(this.approveErrorLine(plan, t)))
      .when(Boolean(totals), (el) => el.child(h_flex().pl(18).pt(4).gap(4).items_center()
        .child(this.metricsArrow(`plan-mx-${plan.key}`, open && this.anyMetricsOpen(plan), t, (cx) => this.togglePlanMetrics(plan, open, cx)))
        .child(div().px(2).text_size(11).font_semibold().text_color(t.muted).child("Total"))
        .children(this.metricsPills(totals.secs, totals.count, totals.cost, t))))
      .child(div().pl(18).child(this.progress(plan, t)))
      .when(Boolean(crew) && (crew.leads.size > 0 || crew.plan.length > 0), (el) => el.child(div().pl(18).pt(6).child(this.agentRow([
        ...[...crew.leads].map((a) => terminals().find((x) => x.address === a)).filter(Boolean).map((l) => [l, `lead · ${this.agentName(l)}`]),
        ...crew.plan.map((w) => [w, this.agentName(w)])], t))))
      .when(open && total > 0, (el) => el.child(v_flex().mt(6).gap(1).children(plan.tickets.map((tk) => this.ticketRow(plan, tk, t, crew?.tickets.get(tk.id) ?? [])))));
  }

  render(cx) {
    const now = activeSpace()?.id ?? null;
    if (now !== this.scannedSpace) { this.repos = []; this.loading = true; this.scan(cx); }
    const t = theme();
    const all = this.repos.flatMap((r) => r.plans);
    const archivedCount = all.filter(inactive).length;
    const awaiting = all.filter((p) => p.status === "AWAITING APPROVAL").length;
    const active = all.filter((p) => !inactive(p)).length;
    const head = [active ? `${active} active` : null, awaiting ? `${awaiting} awaiting approval` : null].filter(Boolean).join(" · ");

    const items = [], live = this.liveAgents(cx);
    for (const repo of this.repos) {
      const { byPlan, loose } = this.attribute(repo, live);
      for (const [key, crew] of byPlan) this.crewByPlan.set(key, crew);
      const shown = repo.plans.filter((p) => this.showArchived || !inactive(p));
      if (!shown.length) continue;
      items.push(h_flex().px(4).pt(4).gap(6).items_center().text_size(11).text_color(t.dim)
        .child(div().font_semibold().child(repo.name.toUpperCase()))
        .child(div().flex_1().h(1).bg(t.border)));
      for (const plan of shown) items.push(this.planCard(plan, t, byPlan.get(plan.key)));
      if (loose.length) items.push(div().px(4).child(this.agentRow(loose.map((w) => [w, this.agentName(w)]), t, "Other agents")));
    }
    if (!this.repos.some((r) => r.plans.some((p) => this.showArchived || !inactive(p))))
      items.push(div().p(8).text_size(12).text_color(t.dim)
        .child(this.error || (this.loading ? "Looking for plans…" : `No active plans in ${PLANS_DIR}/ for ${this.spaceName ?? "this space"}`)));

    return v_flex().id("plans").size_full().min_h(0).rounded(10).overflow_hidden().bg(t.background)
      .border_1().border_color(t.border).text_color(t.foreground).text_size(13)
      .child(h_flex().h(42).flex_none().px(14).gap(8).items_center().border_b(1).border_color(t.border)
        .child(div().font_semibold().child("Plans"))
        .child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.dim).child(head))
        .when(archivedCount > 0, (el) => el.child(div().id("plans-archived").flex_none().px(6).py(2).rounded(5).text_size(11).cursor_pointer()
          .text_color(this.showArchived ? t.foreground : t.dim).when(this.showArchived, (el) => el.bg(t.raised))
          .hover((s) => s.bg(t.hover))
          .on_click((_e, cx) => { this.showArchived = !this.showArchived; localStorage.setItem("archived", this.showArchived ? "1" : "0"); cx.notify(); })
          .child(`Archived ${archivedCount}`)))
        .child(div().id("plans-refresh").flex_none().px(5).rounded(5).cursor_pointer().text_color(t.dim)
          .hover((s) => s.bg(t.hover).text_color(t.foreground))
          .on_click((_e, cx) => { this.rootCache.clear(); this.scan(cx); })
          .child(this.scanning ? "…" : "↻")))
      .child(v_flex().id("plans-list").flex_1().min_h(0).overflow_y_scrollbar().p(8).gap(8).children(items));
  }
}
