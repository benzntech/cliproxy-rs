import type { Data } from "./core";

// The management key lives only in this module's memory. It is never written to storage.
// Requests go only to the server that served this page: the API sits next to it
// (/management.html -> /v8/management, also under a reverse-proxy path prefix).
export const base = new URL(".", location.href).href.replace(/\/$/, "");
let key = "";
let revision = 0;
let hooks: {
  unauthorized(): void;
  missing(method: string, path: string): void;
  meta(h: Headers | null): void;
} = { unauthorized() {}, missing() {}, meta() {} };

export class ApiError extends Error {
  constructor(
    message: string,
    public status: number,
    public code: string,
    public method: string,
    public path: string,
  ) {
    super(message);
  }
  /** The server does not implement this route or method (Rust 501/405, Go's empty 404). */
  get missing() {
    return this.status === 501 || this.status === 405 || (this.status === 404 && !this.code);
  }
}

export function connect(secret: string, h: typeof hooks) {
  key = secret;
  hooks = h;
  revision++;
}
export function disconnect() {
  key = "";
  revision++;
}
export const endpoint = () => `${base}/v8/management`;
export const route = (path: string) => path.split("?")[0];

async function send(path: string, method: string, body?: unknown) {
  if (!key) throw new Error("Sign in with your management key.");
  const at = revision;
  const headers: Record<string, string> = { Authorization: `Bearer ${key}` };
  const yaml = path === "/config.yaml";
  if (body !== undefined && !(body instanceof FormData))
    headers["Content-Type"] = yaml ? "application/yaml" : "application/json";
  let response: Response;
  try {
    response = await fetch(endpoint() + path, {
      method,
      headers,
      body: body === undefined || body instanceof FormData || yaml ? (body as BodyInit) : JSON.stringify(body),
      signal: AbortSignal.timeout(path.includes("/refresh") ? 300_000 : 30_000),
      cache: "no-store",
      redirect: "error",
    });
  } catch (e) {
    if (at === revision) hooks.meta(null);
    throw new Error(
      at !== revision
        ? "Connection changed. Try again."
        : e instanceof Error && e.name === "TimeoutError"
          ? "The server did not answer in time."
          : "Cannot reach the server. Check that cliproxy is still running.",
    );
  }
  if (at !== revision) throw new Error("Connection changed. Try again.");
  hooks.meta(response.headers);
  return response;
}

export async function api(
  path: string,
  method = "GET",
  body?: unknown,
  format: "json" | "text" | "blob" = "json",
): Promise<any> {
  const at = revision;
  const response = await send(path, method, body);
  const ok = response.ok;
  const value = !ok
    ? await response.json().catch(() => ({}))
    : format === "blob"
      ? await response.blob()
      : format === "text"
        ? await response.text()
        : response.status === 204
          ? {}
          : await response.json();
  // A body that finishes after sign-out or a reconnect belongs to the old session.
  if (at !== revision) throw new Error("Connection changed. Try again.");
  if (ok) return value;
  if (response.status === 401) hooks.unauthorized();
  const error = new ApiError(
    String(value.message || value.error || `HTTP ${response.status}`),
    response.status,
    String(value.code || value.error || ""),
    method,
    route(path),
  );
  if (error.missing) {
    error.message = `Not available on this server (${method} ${route(path)} → ${response.status}).`;
    hooks.missing(method, route(path));
  }
  throw error;
}
/** True when the server lacks the route; other errors are real failures. */
export const missing = (e: unknown) => e instanceof ApiError && e.missing;
export const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Asks this proxy for its model list with a client key, as a tool would. No upstream call. */
export async function clientModels(clientKey: string): Promise<string[]> {
  const r = await fetch(`${base}/v1/models`, { headers: { Authorization: `Bearer ${clientKey}` }, cache: "no-store" });
  if (r.status === 401) throw new Error("The proxy rejected this key. Check that it is listed under Client keys.");
  if (!r.ok) throw new Error(`The proxy answered HTTP ${r.status}. Check Logs for the reason.`);
  return ((await r.json()).data || []).map((m: Data) => String(m.id));
}

/** Fetches a plugin-registered route (under /v0/resource/... or /v0/management/...) using the in-memory key. */
export async function pluginRoute(path: string, method = "GET"): Promise<{ contentType: string; body: string }> {
  if (!key) throw new Error("Sign in with your management key.");
  const p = path.startsWith("/") ? path : `/${path}`;
  const url = p.startsWith("/v0/") ? `${base}${p}` : `${base}/v0/management${p}`;
  const r = await fetch(url, {
    method,
    headers: { Authorization: `Bearer ${key}` },
    signal: AbortSignal.timeout(30_000),
    cache: "no-store",
    redirect: "error",
  });
  if (r.status === 401) hooks.unauthorized();
  const body = await r.text();
  if (!r.ok) throw new Error(body || `HTTP ${r.status}`);
  return { contentType: r.headers.get("content-type") || "text/plain", body };
}

/** Sends a non-streaming /v1/chat/completions probe using a client key. */
export async function testChat(clientKey: string, model: string, prompt: string): Promise<{ model: string; reply: string; ms: number }> {
  const t0 = performance.now();
  const r = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { Authorization: `Bearer ${clientKey}`, "Content-Type": "application/json" },
    body: JSON.stringify({ model, messages: [{ role: "user", content: prompt }], max_tokens: 128 }),
    signal: AbortSignal.timeout(30_000),
    cache: "no-store",
  });
  const ms = Math.round(performance.now() - t0);
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data?.error?.message || `HTTP ${r.status}`);
  const reply = String(data?.choices?.[0]?.message?.content ?? "");
  return { model: String(data?.model || model), reply, ms };
}

export type ChatMessage = { role: "user" | "assistant" | "system"; content: string };
export type ChatMetrics = { ttft: number | null; ms: number; input: number; output: number; model: string };
/**
 * Streams a /v1/chat/completions request with a client key, calling `onText` with the reply
 * so far and resolving once with its timings and usage. `signal` cancels the request; that
 * rejects with an AbortError the caller can treat as a stop, not a failure.
 */
export async function sseChat(
  clientKey: string,
  model: string,
  messages: ChatMessage[],
  onText: (text: string) => void,
  signal?: AbortSignal,
  params: { temperature?: number; max_tokens?: number } = {},
): Promise<ChatMetrics> {
  const t0 = performance.now();
  const body: Record<string, unknown> = { model, messages, stream: true, stream_options: { include_usage: true } };
  if (params.temperature !== undefined) body.temperature = params.temperature;
  if (params.max_tokens) body.max_tokens = params.max_tokens;
  const r = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { Authorization: `Bearer ${clientKey}`, "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal,
    cache: "no-store",
  });
  if (!r.ok) {
    const data = await r.json().catch(() => ({}));
    throw new Error(data?.error?.message || `HTTP ${r.status}`);
  }
  if (!r.body) throw new Error("The proxy sent no stream body.");
  const reader = r.body.getReader();
  const decoder = new TextDecoder();
  let raw = "";
  let text = "";
  let ttft: number | null = null;
  let input = 0;
  let output = 0;
  let resolved = model;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    raw += decoder.decode(value, { stream: true });
    let nl: number;
    while ((nl = raw.indexOf("\n")) >= 0) {
      const line = raw.slice(0, nl).trim();
      raw = raw.slice(nl + 1);
      if (!line.startsWith("data:")) continue;
      const data = line.slice(5).trim();
      if (data === "[DONE]") continue;
      let chunk: any;
      try {
        chunk = JSON.parse(data);
      } catch {
        continue;
      }
      resolved = String(chunk?.model || resolved);
      const delta = chunk?.choices?.[0]?.delta?.content;
      if (typeof delta === "string" && delta) {
        if (ttft === null) ttft = Math.round(performance.now() - t0);
        text += delta;
        onText(text);
      }
      const usage = chunk?.usage;
      if (usage) {
        input = Number(usage.prompt_tokens) || input;
        output = Number(usage.completion_tokens) || output;
      }
    }
  }
  return { ttft, ms: Math.round(performance.now() - t0), input, output: output || Math.ceil(text.length / 4), model: resolved };
}

export type RawResult = { status: number; ms: number; headers: [string, string][]; body: string };
/**
 * Sends an arbitrary body to a client-key data-plane path (`/v1/...`, `/v1beta/...`) and
 * returns the raw status, headers and text. Used by the Playground's protocol tester.
 */
export async function rawClientCall(clientKey: string, path: string, method = "POST", body?: string, signal?: AbortSignal): Promise<RawResult> {
  const t0 = performance.now();
  const r = await fetch(`${base}${path.startsWith("/") ? path : `/${path}`}`, {
    method,
    headers: { Authorization: `Bearer ${clientKey}`, "x-api-key": clientKey, "x-goog-api-key": clientKey, "anthropic-version": "2023-06-01", "Content-Type": "application/json" },
    body: method === "GET" ? undefined : body || "{}",
    signal,
    cache: "no-store",
  });
  const text = await r.text();
  return { status: r.status, ms: Math.round(performance.now() - t0), headers: [...r.headers], body: text };
}

/** The four wire formats the proxy accepts on its client routes, with a sample body each. */
export const PROTOCOLS = [
  { id: "chat", name: "OpenAI Chat", method: "POST", path: "/v1/chat/completions" },
  { id: "responses", name: "OpenAI Responses", method: "POST", path: "/v1/responses" },
  { id: "messages", name: "Anthropic Messages", method: "POST", path: "/v1/messages" },
  { id: "gemini", name: "Gemini", method: "POST", path: "/v1beta/models/{model}:generateContent" },
] as const;
export function protocolBody(id: (typeof PROTOCOLS)[number]["id"], model: string, prompt: string): string {
  const text = prompt || "Hello";
  switch (id) {
    case "responses":
      return JSON.stringify({ model, input: text, max_output_tokens: 128 }, null, 2);
    case "messages":
      return JSON.stringify({ model, max_tokens: 128, messages: [{ role: "user", content: text }] }, null, 2);
    case "gemini":
      return JSON.stringify({ contents: [{ parts: [{ text }] }], generationConfig: { maxOutputTokens: 128 } }, null, 2);
    default:
      return JSON.stringify({ model, max_tokens: 128, messages: [{ role: "user", content: text }] }, null, 2);
  }
}
/** The protocol's real URL, with `{model}` filled in for Gemini. */
export const protocolPath = (id: string, model: string) =>
  PROTOCOLS.find((p) => p.id === id)?.path.replace("{model}", encodeURIComponent(model || "MODEL")) || "/v1/chat/completions";

export async function configValue(path: string, fallback: unknown) {
  try {
    return await api(path);
  } catch (e) {
    if (e instanceof ApiError && e.status === 404 && e.code === "not_found") return fallback;
    throw e;
  }
}

export function download(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob),
    a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
