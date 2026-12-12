// Pure helpers. No DOM, no network: everything here is covered by core.test.ts.
export type Data = Record<string, any>;
export type Lamp = "ok" | "warn" | "bad" | "off";

export function fieldPath(path: string): string {
  return (
    "/config/" +
    path
      .split("/")
      .map((part) => {
        if (!part || part === "." || part === ".." || /[\\\x00-\x1f\x7f]/.test(part))
          throw new Error("Invalid configuration path.");
        return encodeURIComponent(part);
      })
      .join("/")
  );
}

export function readPath(value: Data, path: string, fallback: any = undefined): any {
  return path.split("/").reduce((v, k) => v?.[k], value) ?? fallback;
}

export function equal(a: any, b: any): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const keys = Object.keys(a);
  return (
    keys.length === Object.keys(b).length &&
    keys.every((k) => Object.hasOwn(b, k) && equal(a[k], b[k]))
  );
}

/** Reuse previous objects that did not change, so keyed lists skip unchanged rows. */
export function reconcile<T extends Data>(prev: T[], next: T[], key: (v: T) => string): T[] {
  const old = new Map(prev.map((v) => [key(v), v]));
  return next.map((v) => {
    const p = old.get(key(v));
    return p && equal(p, v) ? p : v;
  });
}

export function lineDiff(before: string, after: string): { kind: string; text: string }[] {
  const a = before.split("\n"),
    b = after.split("\n");
  let start = 0,
    end = 0;
  while (start < Math.min(a.length, b.length) && a[start] === b[start]) start++;
  while (end < Math.min(a.length, b.length) - start && a[a.length - 1 - end] === b[b.length - 1 - end])
    end++;
  return [
    ...a.slice(0, start).map((text) => ({ kind: "same", text })),
    ...a.slice(start, a.length - end).map((text) => ({ kind: "removed", text })),
    ...b.slice(start, b.length - end).map((text) => ({ kind: "added", text })),
    ...a.slice(a.length - end).map((text) => ({ kind: "same", text })),
  ];
}

const names: Record<string, string> = {
  claude: "Claude",
  anthropic: "Claude",
  codex: "Codex",
  gemini: "Gemini",
  vertex: "Vertex",
  aistudio: "AI Studio",
  antigravity: "Antigravity",
  kimi: "Kimi",
  "kimi-ai": "Kimi (kimi.ai)",
  xai: "xAI",
  meta: "Meta",
  devin: "Devin",
  "openai-compatibility": "OpenAI-compatible",
  interactions: "Interactions",
};
export const label = (id: string) => names[id] || id;
export const provider = (a: Data) => String(a.provider || a.type || "unknown").replace("anthropic", "claude");
export const credName = (a: Data) => String(a.email || a.label || a.account || a.name);
/** A random client key: "sk-" and 48 hex characters. */
export const newKey = () => `sk-${Array.from(crypto.getRandomValues(new Uint8Array(24)), (n) => n.toString(16).padStart(2, "0")).join("")}`;
/** Small flags this browser keeps for the first-run card. Never keys. */
export const flag = {
  get: (k: string) => {
    try {
      return localStorage.getItem(`cliproxy-${k}`);
    } catch {
      return null;
    }
  },
  set: (k: string, v: string) => {
    try {
      localStorage.setItem(`cliproxy-${k}`, v);
    } catch {}
  },
};
export const mask = (k: string) => (k.length > 10 ? `${k.slice(0, 3)}…${k.slice(-4)}` : "••••");

/** Durations like 45s, 4m, 2h 5m, 3d. */
export function span(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.round(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 48) return m % 60 ? `${h}h ${m % 60}m` : `${h}h`;
  return `${Math.round(h / 24)}d`;
}
export function ago(value: unknown, now = Date.now()): string {
  const t = typeof value === "number" ? value : Date.parse(String(value ?? ""));
  if (Number.isNaN(t) || t <= 0) return "";
  return now - t < 45_000 ? "just now" : `${span(now - t)} ago`;
}

export type CredState = { lamp: Lamp; label: string; detail: string; until?: number };
/** One state per credential, derived only from fields Go's /credentials reports. */
export function credState(a: Data, now = Date.now()): CredState {
  if (a.disabled) return { lamp: "off", label: "Disabled", detail: "" };
  const all: Data[] = Array.isArray(a.cooldowns) ? a.cooldowns : [];
  // cliproxy-rs: recover_at is the upstream's stated reset when the trust bound cut it.
  const limited = all
    .filter((c) => c.scope !== "model" && Date.parse(c.recover_at) > now)
    .map((c) => [Date.parse(c.recover_at), Date.parse(c.retry_at)])[0];
  if (limited) {
    const next = limited[1] > now ? `in ${span(limited[1] - now)}` : "on next request";
    return {
      lamp: "warn",
      label: `Limited until ${new Date(limited[0]).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" })} · next check ${next}`,
      detail: a.status_message || "",
      until: limited[0],
    };
  }
  const cooldowns = all.filter((c) => Date.parse(c.retry_at) > now);
  const whole = cooldowns.filter((c) => c.scope !== "model");
  const until = Math.min(
    ...whole.map((c) => Date.parse(c.retry_at)),
    a.unavailable && a.next_retry_after ? Date.parse(a.next_retry_after) : Infinity,
  );
  if (until < Infinity && until > now)
    return { lamp: "warn", label: `Cooling ${span(until - now)}`, detail: a.status_message || "", until };
  if (a.unavailable || a.status === "error")
    return {
      lamp: "bad",
      // An expired or revoked sign-in is fixed by connecting the account again.
      label: /\b401\b|unauthori[sz]ed|invalid_grant|revoked|refresh token/i.test(a.status_message || "")
        ? "Sign in again"
        : a.unavailable ? "Unavailable" : "Error",
      detail: a.status_message || "",
    };
  const models = cooldowns.length - whole.length;
  const detail = models ? `${models} model${models > 1 ? "s" : ""} cooling` : "";
  if (["active", "ok", ""].includes(String(a.status ?? "")))
    return { lamp: "ok", label: "Ready", detail };
  return { lamp: "off", label: String(a.status), detail };
}

export type Buckets = { total: number[]; failed: number[] };
/** Go reports 20 ten-minute buckets per credential. Null means the server did not report history. */
export function buckets(a: Data): Buckets | null {
  if (!Array.isArray(a.recent_requests)) return null;
  const rows = a.recent_requests as Data[];
  return {
    total: rows.map((b) => (Number(b.success) || 0) + (Number(b.failed) || 0)),
    failed: rows.map((b) => Number(b.failed) || 0),
  };
}
export function sumBuckets(list: (Buckets | null)[]): Buckets | null {
  const known = list.filter((b): b is Buckets => !!b);
  if (!known.length) return null;
  const n = Math.max(...known.map((b) => b.total.length));
  const add = (k: keyof Buckets) =>
    Array.from({ length: n }, (_, i) =>
      known.reduce((s, b) => s + (b[k][i - (n - b[k].length)] || 0), 0),
    );
  return { total: add("total"), failed: add("failed") };
}
export const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
/** Map a count to five steps; any non-zero count is at least step 1. */
export const level = (n: number, max: number) => (n <= 0 || max <= 0 ? 0 : Math.max(1, Math.ceil((n / max) * 4)));

// Usage records also carry client keys, IPs, and response bodies. Keep display fields only.
export type Event = {
  at: number;
  latency: number;
  ttft: number;
  failed: boolean;
  status: number;
  model: string;
  provider: string;
  auth: string;
  id: string;
  input: number;
  output: number;
  reasoning: number;
  cacheRead: number;
  cacheWrite: number;
  cacheWrite5m: number;
  cacheWrite1h: number;
  apiKey: string;
  responseModel: string;
};
/** Display fields only; `raw.tokens` holds every breakdown the server reports. */
export function cleanEvent(raw: Data): Event {
  const t = Date.parse(String(raw.timestamp));
  const tokens: Data = raw.tokens || {};
  const n = (v: unknown) => Number(v) || 0;
  return {
    at: Number.isNaN(t) ? Date.now() : t,
    latency: n(raw.latency_ms),
    ttft: n(raw.ttft_ms),
    failed: raw.failed === true,
    status: Number(raw.fail?.status_code) || (raw.failed === true ? 0 : 200),
    model: String(raw.alias || raw.model || "unknown"),
    provider: String(raw.provider || "unknown"),
    auth: String(raw.auth_index || ""),
    id: String(raw.request_id || ""),
    input: n(tokens.input_tokens),
    output: n(tokens.output_tokens),
    reasoning: n(tokens.reasoning_tokens),
    cacheRead: n(tokens.cache_read_tokens) || n(tokens.cached_tokens),
    cacheWrite: n(tokens.cache_creation_tokens),
    cacheWrite5m: n(tokens.cache_creation_5m_tokens),
    cacheWrite1h: n(tokens.cache_creation_1h_tokens) || n(tokens.cache_creation_tokens),
    apiKey: raw.api_key ? mask(String(raw.api_key)) : "",
    responseModel: String(raw.response_model || ""),
  };
}
const median = (v: number[]) => {
  const s = v.filter((n) => n > 0).sort((a, b) => a - b);
  return s.length ? s[Math.floor((s.length - 1) / 2)] : null;
};
const percentile = (v: number[], p: number) => {
  const s = v.filter((n) => n > 0).sort((a, b) => a - b);
  return s.length ? s[Math.min(s.length - 1, Math.floor((s.length - 1) * p))] : null;
};
type Group = { count: number; failed: number; input: number; output: number; reasoning: number; cacheRead: number; cacheWrite: number };
const emptyGroup = (): Group => ({ count: 0, failed: 0, input: 0, output: 0, reasoning: 0, cacheRead: 0, cacheWrite: 0 });
function groupBy(events: Event[], key: (e: Event) => string): { name: string; count: number; failed: number; input: number; output: number; reasoning: number; cacheRead: number; cacheWrite: number }[] {
  const map = new Map<string, Group>();
  for (const e of events) {
    const name = key(e);
    if (!name) continue;
    const g = map.get(name) || emptyGroup();
    g.count++;
    g.failed += +e.failed;
    g.input += e.input;
    g.output += e.output;
    g.reasoning += e.reasoning;
    g.cacheRead += e.cacheRead;
    g.cacheWrite += e.cacheWrite;
    map.set(name, g);
  }
  return [...map.entries()].map(([name, g]) => ({ name, ...g })).sort((a, b) => b.count - a.count);
}
export function usageStats(events: Event[]) {
  return {
    count: events.length,
    failed: events.filter((e) => e.failed).length,
    latency: median(events.map((e) => e.latency)),
    p95: percentile(events.map((e) => e.latency), 0.95),
    ttft: median(events.map((e) => e.ttft)),
    ttft95: percentile(events.map((e) => e.ttft), 0.95),
    input: sum(events.map((e) => e.input)),
    output: sum(events.map((e) => e.output)),
    reasoning: sum(events.map((e) => e.reasoning)),
    cacheRead: sum(events.map((e) => e.cacheRead)),
    cacheWrite: sum(events.map((e) => e.cacheWrite)),
    cacheWrite5m: sum(events.map((e) => e.cacheWrite5m)),
    cacheWrite1h: sum(events.map((e) => e.cacheWrite1h)),
    // Share of prompt tokens served from cache: reads over reads plus uncached input.
    cacheHit: (() => {
      const read = sum(events.map((e) => e.cacheRead));
      const total = read + sum(events.map((e) => e.input));
      return total ? Math.round((read / total) * 1000) / 10 : null;
    })(),
    models: groupBy(events, (e) => e.model),
    providers: groupBy(events, (e) => e.provider),
    auths: groupBy(events, (e) => e.auth),
    apiKeys: groupBy(events, (e) => e.apiKey),
  };
}

/**
 * Per-1M-token USD prices for the model families this dashboard sees most. `[pattern,
 * input, cachedRead, cacheWrite, output]`; a prefix or substring match, first wins.
 * Users can override rates in the Usage page's pricing drawer.
 */
const PRICE_TABLE: [string, number, number, number, number][] = [
  ["claude-opus-4", 15, 1.5, 18.75, 75],
  ["claude-opus", 15, 1.5, 18.75, 75],
  ["claude-sonnet", 3, 0.3, 3.75, 15],
  ["claude-haiku", 0.8, 0.08, 1, 4],
  ["gpt-6", 5, 0.5, 6.25, 20],
  ["gpt-5", 5, 0.5, 6.25, 20],
  ["gpt-4o", 2.5, 1.25, 2.5, 10],
  ["gpt-4.1", 2, 0.5, 2, 8],
  ["o1", 15, 7.5, 15, 60],
  ["o3", 2, 0.5, 2, 8],
  ["gemini-4", 3.5, 0.875, 3.5, 14],
  ["gemini-3", 1.25, 0.3125, 1.25, 5],
  ["gemini-2", 1.25, 0.3125, 1.25, 5],
  ["deepseek", 0.27, 0.07, 0.27, 1.1],
  ["glm", 0.6, 0.11, 0.6, 2.2],
  ["kimi", 0.6, 0.15, 0.6, 2.5],
  ["qwen", 0.4, 0.1, 0.4, 1.2],
  ["llama", 0.2, 0.05, 0.2, 0.6],
];
export type Rate = [number, number, number, number];
/** The price tuple for one model name, or null when unpriced. */
export const priceFor = (model: string, custom: Record<string, Rate> = {}): Rate | null => {
  const m = model.toLowerCase();
  for (const [pattern, rate] of Object.entries(custom)) if (m.includes(pattern.toLowerCase())) return rate;
  const hit = PRICE_TABLE.find(([p]) => m.includes(p));
  return hit ? [hit[1], hit[2], hit[3], hit[4]] : null;
};
/** Estimated USD cost per token fields; unpriced models cost 0 and are counted as unpriced. */
export function estimateCost(events: Event[], custom: Record<string, Rate> = {}) {
  let usd = 0;
  let unpriced = 0;
  const byModel = new Map<string, number>();
  for (const e of events) {
    const rate = priceFor(e.model, custom);
    if (!rate) {
      unpriced++;
      continue;
    }
    const cost = ((e.input - e.cacheRead) * rate[0] + e.cacheRead * rate[1] + e.cacheWrite * rate[2] + (e.output + e.reasoning) * rate[3]) / 1e6;
    usd += cost;
    byModel.set(e.model, (byModel.get(e.model) || 0) + cost);
  }
  return { usd, unpriced, byModel: [...byModel.entries()].map(([model, usd]) => ({ model, usd })).sort((a, b) => b.usd - a.usd) };
}

/** CSV text for a header row and body rows; cells are quoted when they hold separators. */
export function toCsv(header: string[], rows: (string | number | boolean | null | undefined)[][]): string {
  const cell = (v: string | number | boolean | null | undefined) => {
    const s = String(v ?? "");
    return /[",\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s;
  };
  return [header, ...rows].map((r) => r.map(cell).join(",")).join("\n");
}

/** One payload rule's conditions: the pricey-to-hand-write matcher fields the schema allows. */
export type PayloadConditions = { fromProtocol: string; match: string; notMatch: string; exist: string; notExist: string; headers: string };
export const blankConditions = (): PayloadConditions => ({ fromProtocol: "", match: "{}", notMatch: "{}", exist: "", notExist: "", headers: "" });
/**
 * What one payload rule's model matcher holds, or null when the rule has no matchers. Reads
 * the first model entry; the editor edits one matcher per rule, as the design shows one.
 */
export function readConditions(rule: Data): PayloadConditions | null {
  const m: Data | undefined = Array.isArray(rule?.models) ? rule.models[0] : undefined;
  if (!m) return null;
  const list = (v: unknown) => (Array.isArray(v) ? v.map(String).join(", ") : "");
  const json = (v: unknown) => (v && typeof v === "object" ? JSON.stringify(v, null, 2) : "{}");
  return {
    fromProtocol: String(m["from-protocol"] || ""),
    match: json(m.match),
    notMatch: json(m["not-match"]),
    exist: list(m.exist),
    notExist: list(m["not-exist"]),
    headers: Object.entries<unknown>(m.headers || {}).map(([k, v]) => `${k}: ${v}`).join("\n"),
  };
}
/** Parses the conditions editor back into a model matcher (empty fields omitted). */
export function writeConditions(base: Data, c: PayloadConditions): Data {
  const m: Data = { ...base };
  for (const k of ["from-protocol", "match", "not-match", "exist", "not-exist"] as const) delete m[k];
  const json = (v: string) => {
    const t = v.trim();
    if (!t || t === "{}") return undefined;
    try {
      const parsed = JSON.parse(t);
      return parsed && typeof parsed === "object" ? parsed : undefined;
    } catch {
      return undefined;
    }
  };
  const list = (v: string) => v.split(",").map((s) => s.trim()).filter(Boolean);
  const match = json(c.match);
  const notMatch = json(c.notMatch);
  const exist = list(c.exist);
  const notExist = list(c.notExist);
  const headers = Object.fromEntries(
    c.headers.split("\n").map((line) => line.split(":")).filter(([k, ...rest]) => k?.trim() && rest.length).map(([k, ...rest]) => [k.trim(), rest.join(":").trim()]),
  );
  if (c.fromProtocol.trim()) m["from-protocol"] = c.fromProtocol.trim();
  if (match) m.match = match;
  if (notMatch) m["not-match"] = notMatch;
  if (exist.length) m.exist = exist;
  if (notExist.length) m["not-exist"] = notExist;
  if (Object.keys(headers).length) m.headers = headers;
  return m;
}

/**
 * One usage window. `used` is percent used, or null when the limit has no ceiling (an
 * uncapped extra-usage budget) and only `detail` applies. `source` is the signal-name
 * prefix a passive window was read from.
 */
export type Window = { label: string; used: number | null; reset: string; source?: string; detail?: string };
const clamp = (n: number) => Math.round(Math.max(0, Math.min(100, n)) * 10) / 10;
/** Normalised plugin groups first; then the built-in Claude, Codex and Kimi usage payloads. */
export function quotaWindows(p: string, payload: Data): Window[] {
  const out: Window[] = [];
  if (Array.isArray(payload.groups)) {
    for (const g of payload.groups)
      for (const b of g.buckets || []) {
        const left = b.remainingFraction ?? b.remaining_fraction;
        if (typeof left === "number")
          out.push({
            label: [g.displayName || g.display_name, b.window || b.description].filter(Boolean).join(" · "),
            used: clamp((1 - left) * 100),
            reset: b.resetTime || b.reset_time || "",
          });
      }
    return out;
  }
  if (p === "claude") return claudeWindows(payload);
  if (p === "codex") {
    for (const [k, v] of Object.entries<Data>(payload.rate_limit || payload.rateLimit || {}))
      if (v && typeof v.used_percent === "number")
        out.push({
          label: codexWindow(Number(v.limit_window_seconds), k === "primary_window" ? "Primary limit" : "Secondary limit"),
          used: clamp(v.used_percent),
          reset: v.reset_at
            ? new Date(v.reset_at * 1000).toISOString()
            : Number(v.reset_after_seconds) >= 0 && v.reset_after_seconds !== undefined
              ? new Date(Date.now() + Number(v.reset_after_seconds) * 1000).toISOString()
              : "",
        });
  } else if (p === "kimi" || p === "kimi-ai") {
    for (const [k, v] of Object.entries<Data>(payload.usages || {}))
      if (v?.limit > 0)
        out.push({ label: k.replaceAll("_", " "), used: clamp((Number(v.used) / Number(v.limit)) * 100), reset: String(v.reset_time || "") });
  }
  return out;
}

const percent = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? clamp(v) : null);
/**
 * Claude's legacy buckets, titled as Claude Code's /usage titles them. Anthropic also sends
 * placeholders and buckets Claude Code never shows (iguana_necktie, tangelo,
 * omelette_promotional, seven_day_omelette, seven_day_cowork, seven_day_oauth_apps); they
 * are skipped. cinder_cove has no known title and shows as "Other limit" when set.
 */
const claudeBuckets: [string, string][] = [
  ["five_hour", "Current session"],
  ["seven_day", "Current week (all models)"],
  ["seven_day_sonnet", "Current week (Sonnet only)"],
  ["seven_day_opus", "Current week (Opus only)"],
  ["cinder_cove", "Other limit"],
];
function money(minor: number, places: number, currency: string): string {
  const amount = minor / 10 ** places;
  try {
    return new Intl.NumberFormat("en-US", { style: "currency", currency: currency || "USD" }).format(amount);
  } catch {
    return `${amount.toFixed(places)} ${currency}`;
  }
}

/**
 * Anthropic's /api/oauth/usage, rendered the way Claude Code's /usage renders it. When the
 * `limits` list is present it is the only source: rows are classified by `kind` (never by
 * label) and grouped by `group` in the server's order. Without it the legacy buckets apply.
 * Percentages are percent used, 0 to 100; null means the limit does not apply and is left
 * out, never shown as 0%. Extra usage is in cents and shows only when enabled.
 */
export function claudeWindows(payload: Data): Window[] {
  const out: Window[] = [];
  const limits: Data[] = Array.isArray(payload.limits) ? payload.limits : [];
  if (limits.length) {
    const groups: string[] = [];
    for (const l of limits) if (!groups.includes(String(l?.group))) groups.push(String(l?.group));
    for (const g of groups)
      for (const l of limits) {
        const used = percent(l?.percent);
        if (String(l?.group) !== g || used === null) continue;
        const model = l.scope?.model?.display_name;
        const label =
          l.kind === "session" ? "Current session"
          : l.kind === "weekly_all" ? "Current week (all models)"
          : l.kind === "weekly_scoped" && model ? `Current week (${model} only)`
          : "";
        if (label) out.push({ label, used, reset: l.resets_at || "" });
      }
  } else
    for (const [key, label] of claudeBuckets) {
      const used = percent(payload[key]?.utilization);
      if (used !== null) out.push({ label, used, reset: payload[key].resets_at || "" });
    }
  const extra = payload.extra_usage;
  if (extra?.is_enabled === true && typeof extra.used_credits === "number") {
    const places = extra.decimal_places ?? 2;
    const cur = extra.currency || "USD";
    const cap = typeof extra.monthly_limit === "number" ? extra.monthly_limit : null;
    const spent = money(extra.used_credits, places, cur);
    const used = cap === null ? null : (percent(extra.utilization) ?? (cap > 0 ? clamp((extra.used_credits / cap) * 100) : 0));
    out.push({ label: "Extra usage", used, reset: "", detail: cap === null ? `${spent} spent, no limit` : `${spent} of ${money(cap, places, cur)}` });
  }
  return out;
}

/** A Codex rate-limit window by its length, as the Codex CLI names them. */
const codexWindow = (seconds: number, fallback: string) =>
  seconds === 18_000 ? "5-hour limit" : seconds === 604_800 ? "Weekly limit" : seconds > 0 ? `${span(seconds * 1000)} limit` : fallback;

/**
 * Limits the server observed passively, without asking the provider: Codex rate-limit
 * headers (x-codex-primary-*, x-codex-secondary-*), Claude's anthropic-ratelimit-unified-*
 * headers and Devin's daily and weekly quota.
 */
export function signalWindows(p: string, quota: Data | undefined): Window[] {
  const sig: Data = {};
  for (const [k, v] of Object.entries<string>(quota?.signals || {})) sig[k.toLowerCase()] = v;
  const at = Date.parse(quota?.observed_at) || 0;
  const out: Window[] = [];
  if (p === "codex")
    for (const w of ["primary", "secondary"]) {
      const g = (k: string) => sig[`x-codex-${w}-${k}`];
      const used = parseFloat(g("used-percent")),
        minutes = Number(g("window-minutes"));
      if (Number.isNaN(used)) continue;
      const resetAt = Number(g("reset-at")),
        after = Number(g("reset-after-seconds"));
      out.push({
        label: codexWindow(minutes * 60, w === "primary" ? "Primary limit" : "Secondary limit"),
        used: clamp(used),
        reset: resetAt > 0 ? new Date(resetAt * 1000).toISOString() : after >= 0 && at ? new Date(at + after * 1000).toISOString() : "",
        source: `x-codex-${w}-`,
      });
    }
  else if (p === "claude")
    // Claude's anthropic-ratelimit-unified-* headers: utilization is a 0 to 1 fraction and
    // reset is Unix seconds. Labels match claudeWindows, so either source looks the same.
    for (const [w, label] of [
      ["5h", "Current session"],
      ["7d", "Current week (all models)"],
      ["overage", "Extra usage"],
    ]) {
      // Only fully numeric, finite values count: "0.5junk" and "Infinity" are not readings.
      const source = `anthropic-ratelimit-unified-${w}-`,
        num = (k: string) => (sig[source + k]?.trim() ? Number(sig[source + k]) : NaN),
        used = num("utilization"),
        reset = new Date(num("reset") * 1000);
      if (!Number.isFinite(used) || sig[source + "disabled-reason"]) continue;
      out.push({ label, used: clamp(used * 100), reset: reset.getTime() > 0 ? reset.toISOString() : "", source });
    }
  else if (p === "devin")
    for (const w of ["daily", "weekly"]) {
      const left = parseFloat(sig[`${w}_quota_remaining_percent`]);
      if (!Number.isNaN(left))
        out.push({ label: w === "daily" ? "Daily" : "Weekly", used: clamp(100 - left), reset: sig[`${w}_quota_reset_at`] || "", source: `${w}_quota_` });
    }
  return out;
}

/** Signals no window was read from (code-review limits, credits, retry-after), to show as they are. */
export const otherSignals = (quota: Data | undefined, windows: Window[]): [string, string][] =>
  Object.entries<string>(quota?.signals || {}).filter(([k]) => !windows.some((w) => w.source && k.toLowerCase().startsWith(w.source)));

/** routing.strategy values, with a one-line explanation each. `rust`: offered only by cliproxy-rs. */
export const strategies = [
  { value: "round-robin", name: "Round robin", rust: false, help: "Takes the accounts in turn, one request each." },
  { value: "fill-first", name: "Fill first", rust: false, help: "Uses one account until it cools down or reaches a limit, then moves to the next." },
  {
    value: "weighted-round-robin",
    name: "Weighted round robin",
    rust: false,
    help: "Takes the accounts in turn in proportion to each account's weight, set on Accounts.",
  },
  {
    value: "soonest-reset",
    name: "Soonest reset first",
    rust: true,
    help: "Uses the account whose weekly limit resets soonest until it cools down or uses up a window, then moves to the next. Conversations bound to an account stay on it. This is the default.",
  },
] as const;
/** The strategy a configured value selects, aliases included, as the server reads it: unset is soonest reset on cliproxy-rs (`rust`) and round robin on Go; anything else is round robin. */
export function strategy(value: unknown, rust: boolean): (typeof strategies)[number] {
  const v = String(value ?? "").trim().toLowerCase() || (rust ? "soonest-reset" : "round-robin");
  const alias: Record<string, string> = {
    rr: "round-robin", roundrobin: "round-robin", ff: "fill-first", fillfirst: "fill-first",
    wrr: "weighted-round-robin", weightedroundrobin: "weighted-round-robin", "reset-first": "soonest-reset",
  };
  return strategies.find((s) => s.value === (alias[v] || v)) || strategies[0];
}

export const tools = ["Claude Code", "Codex CLI", "Cursor", "OpenAI SDK", "Anthropic SDK", "curl"] as const;
/** A POSIX shell single-quoted literal: nothing inside is expanded. */
const shq = (s: string) => `'${s.replaceAll("'", `'\\''`)}'`;
/** A shell word, quoted only when it holds characters the shell would interpret. */
const shw = (s: string) => (/^[\w@%+=:,./-]+$/.test(s) ? s : shq(s));
/** A double-quoted string that Python and TOML read back unchanged (JSON escapes are valid in both). */
const str = (s: string) => JSON.stringify(s);
/**
 * Setup text for one tool, pointed at this server (base has no trailing slash). Values are
 * quoted for the language they land in, so a key holding $, quotes or backslashes pastes intact.
 */
export function snippet(tool: (typeof tools)[number], base: string, key: string, model: string): string {
  const v1 = `${base}/v1`;
  switch (tool) {
    case "Claude Code":
      // Small-model calls ask for Haiku unless told otherwise; the selected model always exists.
      return `export ANTHROPIC_BASE_URL=${shw(base)}\nexport ANTHROPIC_AUTH_TOKEN=${shq(key)}\nexport ANTHROPIC_MODEL=${shw(model)}\nexport ANTHROPIC_DEFAULT_HAIKU_MODEL=${shw(model)}\nclaude`;
    case "Codex CLI":
      // Only what goes in ~/.codex/config.toml; the key goes in the shell (codexKey).
      return `model = ${str(model)}\nmodel_provider = "cliproxy"\n\n[model_providers.cliproxy]\nname = "cliproxy"\nbase_url = ${str(v1)}\nenv_key = "CLIPROXY_CLIENT_KEY"\nwire_api = "responses"`;
    case "Cursor":
      return `OpenAI API key:            ${key}\nOverride OpenAI Base URL:  ${v1}`;
    case "OpenAI SDK":
      return `from openai import OpenAI\n\nclient = OpenAI(base_url=${str(v1)}, api_key=${str(key)})\nr = client.chat.completions.create(\n    model=${str(model)}, messages=[{"role": "user", "content": "Hello"}]\n)\nprint(r.choices[0].message.content)`;
    case "Anthropic SDK":
      return `import anthropic\n\nclient = anthropic.Anthropic(base_url=${str(base)}, api_key=${str(key)})\nr = client.messages.create(\n    model=${str(model)}, max_tokens=256, messages=[{"role": "user", "content": "Hello"}]\n)\nprint(r.content[0].text)`;
    default:
      return `curl ${shw(`${v1}/models`)} -H ${shq(`Authorization: Bearer ${key}`)}`;
  }
}

/** The shell line that gives Codex CLI the key its config.toml names. */
export const codexKey = (key: string) => `export CLIPROXY_CLIENT_KEY=${shq(key)}`;

/** A quota read for one credential: windows with when they were read, or only an error. */
export type Limits = { windows: Window[]; at: number; error?: string } | { error: string } | null;
export type Bar = { used: number; reset: string } | { why: string };
export type AccountRow = {
  lamp: string;
  word: string;
  sub: string;
  session: Bar;
  weekly: Bar;
  stale: boolean;
  age: string;
  last: string;
  /** Weekly reset time for sorting; Infinity when unknown. */
  next: number;
  /** Can serve now: Ready or In use. */
  ready: boolean;
  low: boolean;
  attention: boolean;
};
const clock = (t: number, now: number) =>
  new Date(t).toLocaleString([], {
    ...(new Date(t).toDateString() === new Date(now).toDateString() ? {} : { weekday: "short" }),
    // 24-hour, as in the approved design: "Cooling until 14:20" fits the status column.
    hourCycle: "h23",
    hour: "2-digit",
    minute: "2-digit",
  });
/**
 * One Accounts row, from what the server reports and what this tab read. "In use" is a request
 * in the latest ten-minute bucket; the server does not say which account it picks, who disabled
 * one or when. Unknown quota is never 0% or 100%: it says why.
 * `live`: the windows came from a check made in this tab (else the server observed them).
 */
export function accountRow(a: Data, q: Limits, live: boolean, source: boolean, now = Date.now()): AccountRow {
  const s = credState(a, now);
  const b = buckets(a);
  const lastAt = b ? b.total.map((n) => n > 0).lastIndexOf(true) : -1;
  const windows = q && "windows" in q ? q.windows.filter((w) => w.used !== null) : [];
  const at = q && "windows" in q ? q.at : 0;
  // Built-in labels, and plugin labels by their window length ("Pro · 5h", "7d").
  const session = windows.find((w) => /session|5-hour|\b5 ?h\b|daily|primary/i.test(w.label));
  const weekly = windows.find((w) => /week.*all|^weekly/i.test(w.label)) || windows.find((w) => /week|\b7 ?d\b|secondary/i.test(w.label));
  const signIn = s.label === "Sign in again";
  const stale = signIn && windows.length > 0;
  const why = a.disabled
    ? "not checked"
    : windows.length
      ? "not reported"
      : q && "error" in q && q.error
        ? "usage read failed"
        : q && "windows" in q
          ? "no usage windows reported"
          : source
          ? "not checked"
          : "no usage source";
  const bar = (w?: Window): Bar =>
    w
      ? {
          used: w.used!,
          reset: stale
            ? `${span(now - at)} old`
            : Date.parse(w.reset) > now
              ? `resets in ${span(Date.parse(w.reset) - now)}`
              : "",
        }
      : { why };
  // Low counts every window the provider reported, named as the bars name them.
  const [hi, hiName] = windows.reduce<[number, string]>(
    (m, w) => (w.used! > m[0] ? [w.used!, w === session ? "Session" : w === weekly ? "Weekly" : w.label] : m),
    [-1, ""],
  );
  const ready = s.lamp === "ok";
  const serving = ready && !!b && b.total[b.total.length - 1] > 0;
  const low = ready && hi >= 85;
  return {
    lamp: serving ? "ok live" : s.lamp,
    word: serving ? "In use" : s.lamp === "warn" && s.until ? `Cooling until ${clock(s.until, now)}` : s.label,
    sub: serving
      ? "serving now"
      : low
        ? `${hiName} ${hi}% used`
        : ready
          ? "can serve now"
          : signIn
            ? "token refused"
            : a.disabled
              ? "not in rotation"
              : s.detail || (s.lamp === "warn" ? "cooling down" : ""),
    session: bar(session),
    weekly: bar(weekly),
    stale,
    age: a.disabled ? "disabled" : !at ? "never checked" : `${live ? "checked" : "seen"} ${ago(at, now)}`,
    last: !b ? "" : lastAt < 0 ? `not in ${b.total.length * 10} min` : lastAt === b.total.length - 1 ? "used now" : `used ${span((b.total.length - 1 - lastAt) * 600_000)} ago`,
    next: (weekly && Date.parse(weekly.reset)) || Infinity,
    ready,
    low,
    attention: s.lamp === "bad",
  };
}

export type ProviderPreset = { id: string; label: string; name: string; url: string; model: string; alias: string; category: string };
/**
 * `[id, category, name, base URL, sample model, alias]`. Positional tuples gzip far smaller
 * than objects, and the dashboard ships every byte to both builds. Curated from OmniRoute's
 * provider catalog: the endpoints people actually start with, not the full 400-entry list.
 */
const PRESET_TABLE: [string, string, string, string, string, string][] = [
  // Frontier labs
  ["openai", "Frontier", "OpenAI", "https://api.openai.com/v1", "gpt-5", "gpt-5"],
  ["anthropic", "Frontier", "Anthropic", "https://api.anthropic.com/v1", "claude-sonnet-4-6", "claude-sonnet-4-6"],
  ["gemini", "Frontier", "Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-3-flash", "gemini-3-flash"],
  ["xai", "Frontier", "xAI", "https://api.x.ai/v1", "grok-4", "grok-4"],
  ["deepseek", "Frontier", "DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat", "deepseek-chat"],
  ["mistral", "Frontier", "Mistral", "https://api.mistral.ai/v1", "mistral-large-latest", "mistral-large"],
  ["cohere", "Frontier", "Cohere", "https://api.cohere.ai/compatibility/v1", "command-r-plus", "command-r-plus"],
  ["perplexity", "Frontier", "Perplexity", "https://api.perplexity.ai", "sonar-pro", "sonar-pro"],
  // Inference hosts
  ["groq", "Inference", "Groq", "https://api.groq.com/openai/v1", "llama-3.3-70b-versatile", "llama-3.3-70b"],
  ["cerebras", "Inference", "Cerebras", "https://api.cerebras.ai/v1", "llama-3.3-70b", "cerebras-llama"],
  ["together", "Inference", "Together", "https://api.together.xyz/v1", "meta-llama/Llama-3.3-70B-Instruct-Turbo", "llama-3.3-70b"],
  ["fireworks", "Inference", "Fireworks", "https://api.fireworks.ai/inference/v1", "accounts/fireworks/models/llama-v3p3-70b-instruct", "fireworks-llama"],
  ["sambanova", "Inference", "SambaNova", "https://api.sambanova.ai/v1", "Meta-Llama-3.3-70B-Instruct", "sambanova-llama"],
  ["siliconflow", "Inference", "SiliconFlow", "https://api.siliconflow.cn/v1", "deepseek-ai/DeepSeek-V3", "siliconflow-deepseek"],
  ["nvidia", "Inference", "Nvidia NIM", "https://integrate.api.nvidia.com/v1", "meta/llama-3.1-405b-instruct", "llama-405b"],
  ["nebius", "Inference", "Nebius", "https://api.studio.nebius.ai/v1", "meta-llama/Llama-3.3-70B-Instruct", "nebius-llama"],
  ["deepinfra", "Inference", "DeepInfra", "https://api.deepinfra.com/v1/openai", "meta-llama/Llama-3.3-70B-Instruct", "deepinfra-llama"],
  ["hyperbolic", "Inference", "Hyperbolic", "https://api.hyperbolic.xyz/v1", "meta-llama/Llama-3.3-70B-Instruct", "hyperbolic-llama"],
  ["novita", "Inference", "Novita", "https://api.novita.ai/v3/openai", "meta-llama/llama-3.3-70b-instruct", "novita-llama"],
  // Gateways and regional
  ["openrouter", "Gateways", "OpenRouter", "https://openrouter.ai/api/v1", "openai/gpt-4o", "gpt-4o"],
  ["anymodel", "Gateways", "AnyModel", "https://anymodel.org/v1", "am/free", "am/free"],
  ["goedelmachines", "Gateways", "GoedelMachines", "https://api.goedelmachines.com/v1", "gpt-5", "gpt-5"],
  ["vercel", "Gateways", "Vercel AI Gateway", "https://ai-gateway.vercel.sh/v1", "openai/gpt-4o", "vercel-gpt-4o"],
  ["moonshot", "Gateways", "Moonshot / Kimi", "https://api.moonshot.ai/v1", "kimi-k2", "kimi-k2"],
  ["zhipu", "Gateways", "Zhipu / GLM", "https://open.bigmodel.cn/api/paas/v4", "glm-5", "glm-5"],
  ["minimax", "Gateways", "MiniMax", "https://api.minimax.chat/v1", "MiniMax-M2", "minimax-m2"],
  ["alibaba", "Gateways", "Alibaba Qwen", "https://dashscope.aliyuncs.com/compatible-mode/v1", "qwen-max", "qwen-max"],
  ["stepfun", "Gateways", "StepFun", "https://api.stepfun.com/v1", "step-2-16k", "step-2"],
  ["yi", "Gateways", "01.AI Yi", "https://api.lingyiwanwu.com/v1", "yi-lightning", "yi-lightning"],
  // Local
  ["ollama", "Local", "Ollama", "http://127.0.0.1:11434/v1", "llama3.2", "llama3.2"],
  ["lmstudio", "Local", "LM Studio", "http://127.0.0.1:1234/v1", "local-model", "local-model"],
  ["vllm", "Local", "vLLM", "http://127.0.0.1:8000/v1", "local-model", "local-model"],
  ["llamacpp", "Local", "llama.cpp", "http://127.0.0.1:8080/v1", "local-model", "local-model"],
  ["mlx", "Local", "MLX", "http://127.0.0.1:11435/v1", "local-model", "local-model"],
];
export const PROVIDER_PRESETS: ProviderPreset[] = PRESET_TABLE.map(([id, category, name, url, model, alias]) => ({
  id,
  category,
  label: name,
  name,
  url,
  model,
  alias,
}));
export const PRESET_CATEGORIES = [...new Set(PRESET_TABLE.map((p) => p[1]))];

export function moveItem<T>(arr: T[], from: number, delta: number): T[] {
  const to = from + delta;
  if (from < 0 || to < 0 || from >= arr.length || to >= arr.length) return arr;
  const copy = [...arr];
  [copy[from], copy[to]] = [copy[to], copy[from]];
  return copy;
}

const stripTags = (s: string) => s.replace(/<[^>]+>/g, "").replace(/&amp;/g, "&").replace(/&rarr;/g, "→").replace(/&lt;/g, "<").replace(/&gt;/g, ">").trim();
export type OmniRouteSnapshot = {
  cards: { label: string; value: string }[];
  models: { model: string; requests: string; failures: string; mismatches: string; tokens: string; status: string }[];
  credentials: { authId: string; requests: string; failures: string; tokens: string; status: string }[];
};
export function parseOmniRouteHTML(raw: string): OmniRouteSnapshot {
  const cards = [...raw.matchAll(/<div class="card"><div class="label">([\s\S]*?)<\/div><div class="value">([\s\S]*?)<\/div><\/div>/g)].map((m) => ({
    label: stripTags(m[1]),
    value: stripTags(m[2]),
  }));
  const tables = [...raw.matchAll(/<tbody>([\s\S]*?)<\/tbody>/g)].map((m) =>
    [...m[1].matchAll(/<tr>([\s\S]*?)<\/tr>/g)].map((r) => [...r[1].matchAll(/<td[^>]*>([\s\S]*?)<\/td>/g)].map((c) => stripTags(c[1]))),
  );
  const models = (tables[1] || []).filter((r) => r.length >= 6).map((r) => ({ model: r[0], requests: r[1], failures: r[2], mismatches: r[3], tokens: r[4], status: r[5] }));
  const credentials = (tables[2] || []).filter((r) => r.length >= 5).map((r) => ({ authId: r[0], requests: r[1], failures: r[2], tokens: r[3], status: r[4] }));
  return { cards, models, credentials };
}

export type PrincipalRow = { principal: string; key: string };
export const parsePrincipalMap = (m: unknown): PrincipalRow[] =>
  m && typeof m === "object" && !Array.isArray(m)
    ? Object.entries(m as Record<string, unknown>).map(([principal, key]) => ({ principal, key: String(key ?? "") }))
    : [];
export const serializePrincipalMap = (rows: PrincipalRow[]): Record<string, string> =>
  Object.fromEntries(rows.filter((r) => r.principal.trim()).map((r) => [r.principal.trim(), r.key.trim()]));

export const OMNIROUTE_STRATEGIES = ["health-first", "priority", "round-robin", "weighted"] as const;
export type ComboTarget = { provider: string; model: string; weight?: number };
export type ComboEntry = { name: string; aliases: string; strategy: string; targets: ComboTarget[] };
export function parseCombos(raw: unknown): ComboEntry[] {
  if (!Array.isArray(raw)) return [];
  return raw.map((c: Data) => ({
    name: String(c?.name ?? ""),
    aliases: Array.isArray(c?.aliases) ? c.aliases.map(String).join(", ") : String(c?.aliases ?? ""),
    strategy: String(c?.strategy ?? "priority"),
    targets: Array.isArray(c?.targets)
      ? c.targets.map((t: Data) => ({
          provider: String(t?.provider ?? ""),
          model: String(t?.model ?? ""),
          ...(Number(t?.weight) > 0 ? { weight: Number(t.weight) } : {}),
        }))
      : [],
  }));
}
export function serializeCombos(rows: ComboEntry[]): Data[] {
  return rows
    .filter((c) => c.name.trim())
    .map((c) => ({
      name: c.name.trim(),
      ...(c.aliases.trim() ? { aliases: c.aliases.split(",").map((s) => s.trim()).filter(Boolean) } : {}),
      strategy: c.strategy.trim() || "priority",
      targets: c.targets
        .filter((t) => t.provider.trim() && t.model.trim())
        .map((t) => ({
          provider: t.provider.trim(),
          model: t.model.trim(),
          ...(Number(t.weight) > 0 ? { weight: Number(t.weight) } : {}),
        })),
    }));
}

export type OmniRouteSettings = {
  strategy: string;
  cooldown_seconds: number;
  max_failures: number;
  stats_path: string;
  anti_model_fallback: boolean;
  opencode_cloak: boolean;
  rephrase_coding_keywords: boolean;
  prompt_injection_guard: boolean;
  block_prompt_injection: boolean;
  strict_antigravity_project: boolean;
  strip_antigravity_headers: boolean;
  laya_url: string;
  laya_timeout_ms: number;
};
export const parseOmniRouteSettings = (raw: Data = {}): OmniRouteSettings => ({
  strategy: String(raw.strategy || "health-first"),
  cooldown_seconds: Number(raw.cooldown_seconds ?? 60),
  max_failures: Number(raw.max_failures ?? 3),
  stats_path: String(raw.stats_path ?? ""),
  anti_model_fallback: raw.anti_model_fallback !== false,
  opencode_cloak: raw.opencode_cloak !== false,
  rephrase_coding_keywords: raw.rephrase_coding_keywords !== false,
  prompt_injection_guard: raw.prompt_injection_guard !== false,
  block_prompt_injection: raw.block_prompt_injection === true,
  strict_antigravity_project: raw.strict_antigravity_project !== false,
  strip_antigravity_headers: raw.strip_antigravity_headers !== false,
  laya_url: String(raw.laya_url ?? "http://127.0.0.1:8787/ask"),
  laya_timeout_ms: Number(raw.laya_timeout_ms ?? 1500),
});
export const serializeOmniRouteSettings = (raw: Data, s: OmniRouteSettings): Data => ({
  ...raw,
  strategy: s.strategy || "health-first",
  cooldown_seconds: Number(s.cooldown_seconds) || 60,
  max_failures: Number(s.max_failures) || 3,
  ...(s.stats_path.trim() ? { stats_path: s.stats_path.trim() } : {}),
  anti_model_fallback: s.anti_model_fallback,
  opencode_cloak: s.opencode_cloak,
  rephrase_coding_keywords: s.rephrase_coding_keywords,
  prompt_injection_guard: s.prompt_injection_guard,
  block_prompt_injection: s.block_prompt_injection,
  strict_antigravity_project: s.strict_antigravity_project,
  strip_antigravity_headers: s.strip_antigravity_headers,
  laya_url: s.laya_url.trim(),
  laya_timeout_ms: Number(s.laya_timeout_ms) || 1500,
});

export const ROUTER_PLUGIN_IDS = ["cpa-smart-router", "omniroute-router"] as const;
export const isRouterPlugin = (id: string) => (ROUTER_PLUGIN_IDS as readonly string[]).includes(id);

export function findRouterPlugin(plugins: Data[] = [], cfg: Data = {}) {
  const match =
    plugins.find((p) => isRouterPlugin(p.id) && p.effective_enabled) ||
    plugins.find((p) => isRouterPlugin(p.id) && p.registered) ||
    plugins.find((p) => isRouterPlugin(p.id)) ||
    plugins.find((p) => p.menus?.length && Array.isArray(readPath(cfg, `plugins/configs/${p.id}/combos`)));
  const configs = readPath(cfg, "plugins/configs", {}) as Data;
  const cfgId = ROUTER_PLUGIN_IDS.find((k) => configs && Object.hasOwn(configs, k));
  const id = String(match?.id || cfgId || ROUTER_PLUGIN_IDS[0]);
  return {
    id,
    plugin: match || null,
    installed: !!match,
    active: !!match?.effective_enabled,
    menuPath: String(match?.menus?.[0]?.path || `/plugins/${id}`),
    cfgPath: fieldPath(`plugins/configs/${id}`),
    rawPath: `plugins/configs/${id}`,
  };
}

export type ApiKeyProviderRow = { provider: string; keys: number; success: number; failed: number; buckets: Buckets | null };
export function apiKeySummary(usageData: Data = {}, cfg: Data = {}) {
  const map = new Map<string, ApiKeyProviderRow>();
  const apiKeys = readPath(cfg, "api-keys", {}) as Data;
  for (const [family, list] of Object.entries(apiKeys)) {
    if (!Array.isArray(list)) continue;
    for (const g of list) {
      const p = family === "openai-compatibility" ? String(g?.name || family).trim().toLowerCase() : family;
      if (!p) continue;
      const cur = map.get(p) || { provider: p, keys: 0, success: 0, failed: 0, buckets: null };
      cur.keys += Array.isArray(g?.keys) ? g.keys.length : 0;
      map.set(p, cur);
    }
  }
  for (const [p, entries] of Object.entries<Data>(usageData || {})) {
    if (!entries || typeof entries !== "object") continue;
    const rows = Object.values<Data>(entries);
    const listBuckets = rows.map((e) =>
      Array.isArray(e?.recent_requests)
        ? {
            total: e.recent_requests.map((b: Data) => (Number(b.success) || 0) + (Number(b.failed) || 0)),
            failed: e.recent_requests.map((b: Data) => Number(b.failed) || 0),
          }
        : null,
    );
    const cur = map.get(p) || { provider: p, keys: rows.length, success: 0, failed: 0, buckets: null };
    if (!cur.keys) cur.keys = rows.length;
    cur.success += rows.reduce((n, e) => n + (Number(e?.success) || 0), 0);
    cur.failed += rows.reduce((n, e) => n + (Number(e?.failed) || 0), 0);
    cur.buckets = sumBuckets([cur.buckets, ...listBuckets]);
    map.set(p, cur);
  }
  const rows = [...map.values()].sort(
    (a, b) => sum(b.buckets?.total || []) - sum(a.buckets?.total || []) || b.success + b.failed - (a.success + a.failed) || a.provider.localeCompare(b.provider),
  );
  const bucketsAll = sumBuckets(rows.map((r) => r.buckets));
  return { rows, buckets: bucketsAll, total: bucketsAll ? sum(bucketsAll.total) : 0, failed: bucketsAll ? sum(bucketsAll.failed) : 0 };
}

export type ModelStatRow = { model: string; requests: number; failures: number; mismatches: number; tokens: number; status: string };
const num = (v: string) => Number(String(v || "0").replaceAll(",", "")) || 0;
export function mergeModelStats(snap: OmniRouteSnapshot | null, creds: Data[] = [], now = Date.now()): ModelStatRow[] {
  const byModel = new Map<string, ModelStatRow>();
  for (const m of snap?.models || []) {
    byModel.set(m.model, {
      model: m.model,
      requests: num(m.requests),
      failures: num(m.failures),
      mismatches: num(m.mismatches),
      tokens: num(m.tokens),
      status: m.status || "ready",
    });
  }
  for (const a of creds) {
    for (const model of Object.keys(a.model_quotas || {})) {
      if (!byModel.has(model)) byModel.set(model, { model, requests: 0, failures: 0, mismatches: 0, tokens: 0, status: "ready" });
    }
    for (const c of Array.isArray(a.cooldowns) ? a.cooldowns : []) {
      if (c?.scope !== "model" || !c.model_key || !(Date.parse(c.retry_at) > now)) continue;
      const cur = byModel.get(c.model_key) || { model: c.model_key, requests: 0, failures: 0, mismatches: 0, tokens: 0, status: "ready" };
      if (cur.status.toLowerCase() === "ready") cur.status = `cooling ${span(Date.parse(c.retry_at) - now)}`;
      byModel.set(c.model_key, cur);
    }
  }
  return [...byModel.values()].sort((a, b) => b.requests - a.requests || b.failures - a.failures || a.model.localeCompare(b.model));
}

export function targetSuggestions(cfg: Data = {}): { providers: string[]; models: string[] } {
  const providers = new Set(["antigravity", "claude", "codex", "gemini", "vertex"]);
  const models = new Set<string>();
  const apiKeys = readPath(cfg, "api-keys", {}) as Data;
  for (const [family, list] of Object.entries(apiKeys)) {
    if (!Array.isArray(list)) continue;
    if (family !== "openai-compatibility" && list.length) providers.add(family);
    for (const g of list) {
      const p = String(g?.name || "").trim().toLowerCase();
      if (family === "openai-compatibility" && p) providers.add(p);
      for (const m of Array.isArray(g?.models) ? g.models : []) {
        const name = String(m?.alias || m?.name || "").trim();
        if (name) models.add(family === "openai-compatibility" && p ? `${p}/${name}` : name);
      }
    }
  }
  const legacyCompat = readPath(cfg, "providers/openai-compatibility", []) as Data[];
  for (const g of Array.isArray(legacyCompat) ? legacyCompat : []) {
    const p = String(g?.name || "").trim().toLowerCase();
    if (p) providers.add(p);
    for (const m of Array.isArray(g?.models) ? g.models : []) {
      const name = String(m?.alias || m?.name || "").trim();
      if (name) models.add(p ? `${p}/${name}` : name);
    }
  }
  for (const list of Object.values(readPath(cfg, "oauth/model-alias", {}) as Data)) {
    for (const m of Array.isArray(list) ? list : []) {
      const name = String(m?.alias || m?.name || "").trim();
      if (name) models.add(name);
    }
  }
  return { providers: [...providers], models: [...models] };
}

export function filterHealth<T extends { status: string }>(rows: T[], query: string, status: string, name: (r: T) => string): T[] {
  const q = query.trim().toLowerCase();
  return rows.filter((r) => {
    const ready = r.status.toLowerCase() === "ready";
    if (status === "ready" && !ready) return false;
    if (status === "cooling" && ready) return false;
    return !q || name(r).toLowerCase().includes(q);
  });
}

export type SimulatedTarget = {
  provider: string;
  model: string;
  weight?: number;
  status: "selected" | "ready" | "cooling" | "disabled" | "unknown";
  detail: string;
};
export type RouteSimulation = {
  resolved: string;
  via: string;
  strategy: string;
  targets: SimulatedTarget[];
};
/**
 * Dry-run a model or combo name against the live credential list: which targets exist, which
 * are cooling, disabled or excluded, and which one the strategy would try first. Client-side
 * only; it reads the same fields the scheduler does (`cooldowns`, `disabled`,
 * `excluded_models`) but never promises the exact pick of a live request.
 */
export function simulateRoute(
  name: string,
  combos: ComboEntry[],
  creds: Data[] = [],
  now = Date.now(),
): RouteSimulation {
  const query = name.trim();
  if (!query) return { resolved: "", via: "", strategy: "", targets: [] };
  const combo = combos.find((c) => c.name === query || c.aliases.split(",").map((a) => a.trim()).includes(query));
  const targets = combo
    ? combo.targets.map((t) => ({ provider: t.provider, model: t.model, weight: t.weight }))
    : [{ provider: "", model: query }];
  const state = (prov: string, model: string) => {
    // A compat group's credentials report its group name (compat_name), not `openai-compatibility`.
    const matches = (a: Data) => !prov || provider(a) === prov || (provider(a) === "openai-compatibility" && String(a.compat_name || "").toLowerCase() === prov.toLowerCase());
    const active = creds.filter(matches);
    if (!active.length) return { status: "unknown" as const, detail: prov ? `no ${prov} account` : "no matching account" };
    const usable = active.filter((a) => {
      if (a.disabled) return false;
      const excluded: string[] = Array.isArray(a.excluded_models) ? a.excluded_models : [];
      if (excluded.some((p) => p === model || (p.endsWith("*") && model.startsWith(p.slice(0, -1))))) return false;
      return true;
    });
    if (!usable.length) return { status: "disabled" as const, detail: "account disabled or model excluded" };
    const cooling = usable.find((a) => (Array.isArray(a.cooldowns) ? a.cooldowns : []).some((c: Data) => (c.scope !== "model" || c.model_key === model) && Date.parse(c.retry_at) > now));
    if (cooling) {
      const cd = (cooling.cooldowns as Data[]).find((c) => (c.scope !== "model" || c.model_key === model) && Date.parse(c.retry_at) > now);
      return { status: "cooling" as const, detail: `cooling ${span(Date.parse(cd!.retry_at) - now)}` };
    }
    return { status: "ready" as const, detail: `${usable.length} account${usable.length > 1 ? "s" : ""} ready` };
  };
  const out: SimulatedTarget[] = [];
  let picked = -1;
  for (const t of targets) {
    const s = state(t.provider, t.model);
    if (picked < 0 && s.status === "ready") picked = out.length;
    out.push({ ...t, ...s });
  }
  if (picked >= 0) out[picked].status = "selected";
  return {
    resolved: combo ? combo.name : query,
    via: combo ? `combo · ${combo.strategy}` : "model",
    strategy: combo?.strategy || "",
    targets: out,
  };
}

export type FieldKind = "bool" | "int" | "str" | "list";
/** One structured settings group: `[tab, path, label, kind, hint]`, path relative to the config root. */
export type Field = [string, string, string, FieldKind, string?];
export const SETTINGS_TABS = ["Routing", "Requests", "Observability", "Server", "OAuth", "Plugins", "Media"] as const;
/**
 * The config sections that only had a raw JSON editor, as compact descriptors for one shared
 * form. Paths are v8 (`crates/cpa-core/src/config/schema.json`); a field missing from the file
 * reads as its default here and is written the first time it is changed.
 */
export const SETTINGS_FIELDS: Field[] = [
  ["Routing", "routing/session-affinity", "Session affinity", "bool"],
  ["Routing", "routing/session-affinity-ttl", "Session affinity TTL", "str", "e.g. 24h"],
  ["Routing", "routing/session-affinity-subagents", "Affinity for subagents", "bool"],
  ["Routing", "routing/force-model-prefix", "Force model prefix", "str", "none"],
  ["Routing", "routing/retry/request-retry", "Retry attempts", "int"],
  ["Routing", "routing/retry/max-retry-credentials", "Max retry credentials", "int"],
  ["Routing", "routing/retry/max-retry-interval", "Max retry interval (s)", "int"],
  ["Routing", "routing/cooldown/disable-cooling", "Disable cooling", "bool"],
  ["Routing", "routing/cooldown/save-cooldown-status", "Save cooldown status", "bool"],
  ["Routing", "routing/cooldown/transient-error-cooldown-seconds", "Transient error cooldown (s)", "int"],
  ["Routing", "routing/cooldown/max-trusted-cooldown", "Max trusted cooldown", "str", "e.g. 1h"],
  ["Routing", "quota-exceeded/switch-project", "Switch project on quota", "bool"],
  ["Routing", "quota-exceeded/switch-preview-model", "Switch preview model on quota", "bool"],
  ["Routing", "credentials/concurrency/max-limit", "Max concurrent requests", "int"],
  ["Routing", "credentials/concurrency/busy-retry-min", "Busy retry min", "str"],
  ["Routing", "credentials/concurrency/busy-retry-max", "Busy retry max", "str"],
  ["Requests", "requests/proxy-url", "Outbound proxy URL", "str", "http://proxy:8080"],
  ["Requests", "requests/tls-handshake-timeout-seconds", "TLS handshake timeout (s)", "int"],
  ["Requests", "requests/passthrough-headers", "Passthrough headers", "list"],
  ["Requests", "requests/nonstream-keepalive-interval", "Nonstream keepalive (s)", "str"],
  ["Requests", "requests/streaming/keepalive-seconds", "Stream keepalive (s)", "int"],
  ["Requests", "requests/streaming/bootstrap-retries", "Stream bootstrap retries", "int"],
  ["Requests", "requests/streaming/send-keepalive-before-ft", "Keepalive before first token", "bool"],
  ["Observability", "observability/logs/debug", "Debug logging", "bool"],
  ["Observability", "observability/logs/logging-to-file", "Log to file", "bool"],
  ["Observability", "observability/logs/logs-max-total-size-mb", "Max log size (MB)", "int"],
  ["Observability", "observability/logs/request-log", "Request logs", "bool"],
  ["Observability", "observability/logs/error-logs-max-files", "Max error logs", "int"],
  ["Observability", "observability/usage/usage-statistics-enabled", "Usage statistics", "bool"],
  ["Observability", "observability/usage/redis-usage-queue-retention-seconds", "Usage queue retention (s)", "int"],
  ["Observability", "observability/usage/claude-cache-telemetry", "Claude cache telemetry", "bool"],
  ["Observability", "observability/pprof/enable", "pprof", "bool"],
  ["Observability", "observability/pprof/addr", "pprof address", "str", "127.0.0.1:8316"],
  ["Server", "server/host", "Listen host", "str", "0.0.0.0"],
  ["Server", "server/port", "Listen port", "int"],
  ["Server", "server/max-request-body-bytes", "Max request body (bytes)", "int"],
  ["Server", "server/trusted-proxies", "Trusted proxies", "list"],
  ["Server", "server/commercial-mode", "Commercial mode", "bool"],
  ["Server", "server/tls/enable", "TLS", "bool"],
  ["Server", "server/tls/cert", "TLS cert path", "str"],
  ["Server", "server/tls/key", "TLS key path", "str"],
  ["Server", "server/discovery/enabled", "Discovery", "bool"],
  ["Server", "server/discovery/service-name", "Discovery name", "str"],
  ["Server", "server/discovery/advertise-management", "Advertise management", "bool"],
  ["Server", "management/allow-remote", "Allow remote management", "bool"],
  ["Server", "management/disable-control-panel", "Disable control panel", "bool"],
  ["Server", "management/disable-auto-update-panel", "Disable panel auto-update", "bool"],
  ["Server", "management/base-url", "Management base URL", "str"],
  ["Server", "access/allow-open-access", "Allow open access", "bool"],
  ["OAuth", "oauth/auth-dir", "Auth directory", "str"],
  ["OAuth", "oauth/auth-auto-refresh-workers", "Auto-refresh workers", "int"],
  ["OAuth", "oauth/settings/max-context-length", "Max context length", "int"],
  ["OAuth", "oauth/providers/aistudio/ws-auth", "AI Studio WS auth", "bool"],
  ["Plugins", "plugins/enabled", "Plugins enabled", "bool"],
  ["Plugins", "plugins/dir", "Plugins directory", "str"],
  ["Media", "multimedia/disable-image-generation", "Disable image generation", "bool"],
  ["Media", "multimedia/gpt-image-2-base-model", "Image base model", "str"],
  ["Media", "multimedia/video-result-auth-cache-ttl", "Video auth cache TTL", "str"],
  ["Media", "compaction/summary-max-tokens", "Compaction summary tokens", "int"],
  ["Media", "compaction/summary-reasoning-effort", "Compaction reasoning effort", "str"],
];

export const BUILT_IN_OAUTH_PROVIDERS = ["claude", "codex", "antigravity", "kimi", "kimi-ai", "xai", "devin", "meta"] as const;

/** All OAuth-capable provider keys, combining built-ins and OAuth-enabled plugins. */
export function oauthProviders(plugins?: Data[] | null): string[] {
  const extra = (plugins || []).filter((p) => p.supports_oauth).map((p) => String(p.oauth_provider || p.id));
  return [...new Set([...BUILT_IN_OAUTH_PROVIDERS, ...extra])];
}

// --- Jailbreaks plugin form -------------------------------------------------

export type JailbreakRow = { match: string; prompt: string; enabled: boolean };
export type JailbreakPrompt = { slug: string; folder: string; blocked: boolean };
export type JailbreakDefault = { family: string; match: string; prompt: string };
export type JailbreakDefaultState = JailbreakDefault & { overridden: boolean; disabled: boolean };
export type JailbreakData = {
  pinned_commit: string;
  prompts: JailbreakPrompt[];
  defaults: JailbreakDefault[];
  counts: { files: number; unique: number; blocked: number; injectable: number; defaults: number };
};

/** Parses `plugins/configs/jailbreaks/mappings`, keeping invalid text for editing. */
export function parseJailbreakRows(raw: unknown): JailbreakRow[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter((r) => r && typeof r === "object" && !Array.isArray(r))
    .map((r: Data) => ({
      match: String(r.match ?? ""),
      prompt: String(r.prompt ?? ""),
      enabled: r.enabled !== false,
    }));
}

/** Writes explicit rows only; built-in defaults are never materialized. */
export function serializeJailbreakRows(rows: JailbreakRow[]): Data[] {
  return rows
    .filter((r) => r.match.trim() || r.prompt.trim())
    .map((r) => ({ match: r.match.trim(), prompt: r.prompt.trim(), enabled: r.enabled }));
}

/** `model:<name>`, `provider:<name>` or `prefix:<text>` with a non-empty name. */
export function validJailbreakMatch(match: string): boolean {
  const m = match.trim().match(/^(model|provider|prefix):(.*)$/i);
  return !!m && m[2].trim().length > 0;
}

/** Case-insensitive, trimmed match key used for duplicate/shadow detection. */
export const jailbreakMatchKey = (match: string): string => match.trim().toLowerCase();

/** Parses the plugin's `/jailbreaks/data` resource; null when it is not usable. */
export function parseJailbreakData(raw: string): JailbreakData | null {
  let value: Data;
  try {
    value = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const prompts = (Array.isArray(value.prompts) ? value.prompts : [])
    .filter((p: Data) => p && typeof p.slug === "string" && p.slug)
    .map((p: Data) => ({ slug: String(p.slug), folder: String(p.folder ?? ""), blocked: p.blocked === true }));
  const defaults = (Array.isArray(value.defaults) ? value.defaults : [])
    .filter((d: Data) => d && typeof d.match === "string" && d.match)
    .map((d: Data) => ({ family: String(d.family ?? ""), match: String(d.match), prompt: String(d.prompt ?? "") }));
  const c = value.counts && typeof value.counts === "object" ? value.counts : {};
  return {
    pinned_commit: String(value.pinned_commit ?? ""),
    prompts,
    defaults,
    counts: {
      files: Number(c.files) || 0,
      unique: Number(c.unique) || prompts.length,
      blocked: Number(c.blocked) || prompts.filter((p) => p.blocked).length,
      injectable: Number(c.injectable) || prompts.filter((p) => !p.blocked).length,
      defaults: Number(c.defaults) || defaults.length,
    },
  };
}

/** Marks a built-in default overridden (or disabled) by an explicit row of the same match. */
export function jailbreakDefaultState(rows: JailbreakRow[], defaults: JailbreakDefault[]): JailbreakDefaultState[] {
  return defaults.map((d) => {
    const key = jailbreakMatchKey(d.match);
    const same = rows.filter((r) => jailbreakMatchKey(r.match) === key);
    return { ...d, overridden: same.length > 0, disabled: same.length > 0 && !same.some((r) => r.enabled) };
  });
}

/** Duplicate explicit match keys (first match wins at runtime). */
export function jailbreakDuplicateMatches(rows: JailbreakRow[]): string[] {
  const seen = new Set<string>();
  const dupes = new Set<string>();
  for (const r of rows) {
    const key = jailbreakMatchKey(r.match);
    if (!key) continue;
    if (seen.has(key)) dupes.add(key);
    seen.add(key);
  }
  return [...dupes];
}
