export type Scene = {
  id: number; start_sec: number; end_sec: number; text: string; visual: string; estimated: boolean;
  kind: "speech" | "quote"; source_ref: string; verified: boolean;
  asset_id: number | null; asset_start: number; fit: "cover" | "contain";
};
export type Plan = { scenes: Scene[]; captions: boolean; dim: number; ambience_id: number | null; ambience_db: number; voice?: { asset_id: number; duration: number; name: string } };
export type Job<T = unknown> = {
  id: number; kind: string; status: "queued" | "running" | "done" | "failed" | "cancelled";
  progress: number; message: string; result: T | null;
};
export type RenderResult = { file: string; srt: string; credits: string; draft: boolean; version: number; duration: number; bytes: number };
export type ImportResult = {
  added: number; unchanged: number; errors: string[]; error_count: number; missing: string[]; missing_count: number;
};
export type Project = {
  id: number; title: string; version: number; recording_id: number; recording_title: string; recording_duration: number;
  start: number; end: number; duration: number; draft: boolean; gaps: number; plan: Plan; job: Job<RenderResult> | null; film: RenderResult | null;
};
export type ProjectRow = { id: number; title: string; version: number; updated: string; duration: number; recording_title: string; film: RenderResult | null; run_id: number | null };
export type Hit = {
  id: number; recording_id: number; title: string; start: number; end: number; text: string; next: string | null; marks: [number, number][];
  source: Source; speaker: string; ready: number; page: number | null; at: number; at_estimated: boolean;
};
export type Source = "dosya" | "sohbet" | "kitap";
export type Book = { uid: string; name: string; pages: number; first_page: number; recordings: number; seconds: number };
export type PageHit = { book_uid: string; name: string; page: number; text: string; marks: [number, number][] };
export type Sentence = { id: number; recording_id: number; title: string; speaker: string; start: number; end: number; text: string; gap: number };
export type BookPage = { uid: string; name: string; page: number; text: string; previous: number | null; following: number | null; sentences: Sentence[] };
export type Asset = {
  id: number; provider: string; kind: "video" | "image" | "audio"; title: string; author: string; page_url: string;
  license: string; license_url: string; credit: string; checked: string; duration: number | null; width: number | null; height: number | null; folder_id: number | null;
};
export type Folder = { id: number; name: string };
export type StockItem = {
  provider: string; provider_id: string; kind: "video" | "image"; title: string; author: string; page_url: string;
  thumb: string | null; duration: number | null; asset_id: number | null;
};
export type Provider = { id: string; name: string; ready: boolean; env: string | null; home: string };
export type StepName = "konu" | "kesit" | "kaynak" | "senaryo" | "kontrol" | "ses" | "goruntu" | "uretim" | "teslim";
export type StepConfig = { gate: boolean; note: string; connection: number | null };
export type VisualConfig = { kind: "sor" | "sade" | "stok" | "karisik" | "kitaplik" | "animasyon" | "blender" | "gorsel" | "video"; style: string; list: string[] };
export type FlowConfig = { steps: Partial<Record<StepName, StepConfig>>; visual: VisualConfig; access: string; source: string; voice: string; target: number; stop_after: string };
export type Flow = { id: number; name: string; builtin: string | null; config: FlowConfig };
export type RunStatus = "suruyor" | "onay" | "durdu" | "iptal" | "bitti";
export type RunRow = { id: number; flow_name: string; topic: string; status: RunStatus; step: StepName; message: string; project_id: number | null; updated: string; title: string | null; progress: number | null; job_message: string | null };
export type Used = { connection: string; model: string; input: number; output: number; cost: number | null; seconds: number };
export type RunStep = { step: StepName; status: string; attempt: number; note: string; output: any; attention: string; used: Used[]; seconds: number | null; updated: string };
export type Run = { id: number; flow_name: string; topic: string; config: FlowConfig; status: RunStatus; step: StepName; message: string; version: number; project_id: number | null; steps: RunStep[]; job: Job | null; films: RenderResult[] };
export type Style = { slug: string; no: number; ad: string; asil: string; kategori: string; ozet: string; durum: "hazir" | "veri" | "gorsel"; agir: boolean; onerilen: boolean; films: number; seconds: number | null; poster: boolean };
export type Fit = "onerilir" | "olur" | "onerilmez";
export type Blender = {
  version: string; installed: boolean; own: boolean; installable: boolean; folder: string; download: number; job: Job | null;
  advice: { level: Fit; text: string }; scenes: { slug: string; ad: string; ozet: string; uygun: string; renk: string; clip: boolean }[];
};
export type Shot3d = { first: number; last: number; scene: string | null; name: string; color: string; why: string; seconds: number };
export type Styles = { installed: boolean; folder: string; styles: Style[] };
export type Connection = {
  id: number; name: string; method: "cli" | "api" | "yerel"; protocol: string; address: string; model: string;
  limit_usd: number | null; limit_tokens: number | null; price_in: number | null; price_out: number | null;
  month_input: number; month_output: number; month_cost: number; has_key: boolean; priced: boolean; program: string | null;
};
/** Abonelikle çalışan bir programın bu bilgisayardaki durumu. */
export type Cli = { protocol: string; name: string; about: string; plan: string; site: string; installed: boolean; signed: boolean; note: string; install: string; login: string; window: boolean; docker: boolean };
export type Access = { method: "cli" | "api" | "coklu" | "yerel"; single: number | null; order: number[]; paid_fallback: boolean };
export type Settings = { access: Access; connections: Connection[]; presets: { name: string; protocol: string; address: string; model?: string }[]; stock: Provider[]; auto_download: boolean; films: number; encoding: { auto: boolean; encoder: string; card: string | null; note: string }; tools: Tool[] };
export type ToolOption = { id: string; name: string; env: string; has_key: boolean; model: string; keys: string; price: string };
/** Bir işin (ses, görsel, video) seçili ücretli aracı ve seçenekleri. */
export type Tool = { kind: "ses" | "gorsel" | "video"; name: string; tool: string; tool_name: string; model: string; voice: string; voice_name: string; ready: boolean; options: ToolOption[] };
export type Voice = { id: string; name: string; about: string; turkish: boolean; preview: string | null };
export type Sounds = { free: number; folder: string; jobs: Job[]; groups: { source: Source; total: number; ready: number; seconds: number; bytes: number; missing_bytes: number; untold: number }[] };

export const STEPS: [StepName, string][] = [["konu", "Konu"], ["kesit", "Kesit"], ["kaynak", "Kaynak"], ["senaryo", "Senaryo"], ["kontrol", "İkinci göz"], ["ses", "Ses"], ["goruntu", "Görüntü"], ["uretim", "Video"], ["teslim", "Teslim"]];
export const RUN_STATUS: Record<RunStatus, string> = { suruyor: "Sürüyor", onay: "Sizi bekliyor", durdu: "Durdu", iptal: "İptal edildi", bitti: "Bitti" };
export const VISUALS: [VisualConfig["kind"], string][] = [["animasyon", "Animasyon"], ["blender", "3B sahneler"], ["stok", "Doğa videoları (otomatik indirilir)"], ["sade", "Sade zemin"], ["karisik", "Doğa videosu, bulunamazsa sade zemin"], ["kitaplik", "Kendi kitaplığım"], ["gorsel", "Yapay zekâ görselleri (ücretli)"], ["video", "Yapay zekâ videoları (ücretli)"], ["sor", "Her seferinde sor"]];

export type Status = { recordings: number; ready: number; seconds: number; segments: number; encoder: string; providers: Provider[]; data: string };

export async function api<T>(path: string, init?: RequestInit & { json?: unknown }): Promise<T> {
  const { json, ...rest } = init ?? {};
  let reply: Response;
  try {
    reply = await fetch(`/api${path}`, {
      ...rest,
      ...(json === undefined ? {} : { body: JSON.stringify(json), headers: { "Content-Type": "application/json" } }),
    });
  } catch (error) {
    if ((error as Error).name === "AbortError") throw error;
    throw new Error("Stüdyoya ulaşılamıyor. Terminalde çalıştığını kontrol edin.");
  }
  if (reply.status === 204) return undefined as T;
  const data = await reply.json().catch(() => null);
  if (!reply.ok) throw new Error(data?.detail ?? "Stüdyo yanıt vermedi. Terminaldeki iletiyi kontrol edin.");
  return data as T;
}

export const active = (job: Job | null | undefined) => job?.status === "queued" || job?.status === "running";

/** İş bitene kadar durumu izler. */
export async function watch<T>(job: Job<T>, onChange: (job: Job<T>) => void, signal?: AbortSignal): Promise<Job<T>> {
  onChange(job);
  while (active(job)) {
    await new Promise((done) => setTimeout(done, 500));
    if (signal?.aborted) return job;
    job = await api<Job<T>>(`/jobs/${job.id}`, { signal });
    onChange(job);
  }
  return job;
}

export const message = (error: unknown) => (error instanceof Error ? error.message : "Beklenmeyen bir hata oluştu.");

export function clock(sec: number, tenths = false) {
  const value = Math.max(0, tenths ? Math.round(sec * 10) / 10 : Math.floor(sec));
  const h = Math.floor(value / 3600), m = Math.floor((value % 3600) / 60), s = value % 60;
  const ss = tenths ? s.toFixed(1).padStart(4, "0") : String(s).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}
export const number = (value: number) => value.toLocaleString("tr-TR");
export const size = (bytes: number) => (bytes >= 1e9 ? `${number(Math.round(bytes / 1e8) / 10)} GB` : `${number(Math.max(1, Math.round(bytes / 1e6)))} MB`);
