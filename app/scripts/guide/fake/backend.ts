import type { Preset, ProjectMeta } from "../../../src/domain";
import type { AiOverview, ListItem, Opened, settings } from "../../../src/ipc";

type ConnRow = settings.ConnRow;

/** 캡처가 매 장 읽어 판정하는 기록. 모르는 명령·앱 로그는 여기에만 쌓인다(no-console). */
export type Probe = { calls: string[]; unknown: string[]; logs: { level: string; msg: string }[] };
declare global {
  interface Window {
    __guide: Probe;
  }
}
export const probe: Probe = { calls: [], unknown: [], logs: [] };
window.__guide = probe;

/** `?shot=<이름>` — 장마다 처음 상태를 고른다. */
const shot = new URLSearchParams(location.search).get("shot") ?? "";

const SUBS = ["claude", "codex", "agy"] as const;
const SUB_STATE: Record<(typeof SUBS)[number], ConnRow["state"]> = { claude: "connected", codex: "loginNeeded", agy: "notInstalled" };
const LAMP = { connected: "green", loginNeeded: "yellow", notInstalled: "gray" } as const;

const row = (id: settings.ConnId, over: Partial<ConnRow>): ConnRow => ({
  id,
  group: "key",
  transport: "http",
  state: null,
  lamp: null,
  auto: false,
  direct: false,
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});

const conns: ConnRow[] = [
  ...SUBS.map((id) => {
    const state = SUB_STATE[id];
    const on = state === "connected";
    return row(id, { group: "sub", transport: "cli", state, lamp: LAMP[state as keyof typeof LAMP], auto: on, direct: on });
  }),
  row("anthropic", { keyLast4: "ab12", direct: true }),
  row("openai", {}),
  row("google", {}),
  row("openrouter", { group: "free", imageInput: false }),
];

const overview: AiOverview = {
  order: [...SUBS],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  general: { theme: "light", chatFont: "medium", spellcheck: true, autoUpdate: false, language: "ko" },
  modelsFailed: [],
  conns,
  disabled: [],
  auto: "claude",
  connBadge: { state: "conn", dots: SUBS.map((id, i) => ({ id, lamp: conns[i].lamp ?? "gray" })) },
  keyLocked: false,
};

const preset: Preset = {
  v: 1,
  id: "fedcba9876543210",
  name: "A3 세로",
  w: 1191,
  h: 1684,
  grid: { cols: 1, rows: 1 },
  outputs: ["png", "pdf"],
  dpi: 300,
  colorSpace: "srgb",
  fileNamePattern: "{project}_{preset}_{n}",
  brand: {
    logos: [],
    colors: ["#E8A0B4"],
    titleFont: { family: "Noto Sans KR", weight: 700 },
    bodyFont: { family: "Noto Sans KR", weight: 400 },
    requiredTexts: [],
    requiredTextPlacement: "bottomMargin",
  },
  safeMargin: { top: 40, bottom: 40, left: 40, right: 40 },
  logoAnchor: "none",
};

const meta: ProjectMeta = {
  v: 1,
  id: "0123456789abcdef",
  name: "빈 포스터",
  createdAt: "2026-12-16T10:00:00+09:00",
  updatedAt: "2026-12-16T10:00:00+09:00",
  presetSourceId: preset.id,
  preset,
  templateId: null,
  lastProvider: null,
  assets: {},
  attachments: [],
};
const opened: Opened = { meta, design: { v: 1, canvas: { w: preset.w, h: preset.h, background: "#FFFFFF" }, elements: [] } };
const projects: ListItem[] = shot === "editor" ? [{ id: meta.id, meta }] : [];
const byId = (args: unknown) => ((args as { id?: string })?.id === meta.id && projects.length ? opened : null);

/** 명령 이름 → 처리 함수. 백엔드 serde 모양 그대로(원천은 src/ipc 묶음 파일의 타입). */
const handlers: Record<string, (args: unknown) => unknown> = {
  settings_get: () => overview,
  settings_usage: (args) => ({
    provider: (args as { provider: string }).provider,
    windows: [],
    plan: null,
    fetchedAt: null,
    error: null,
    deferred: false,
    hidden: false,
  }),
  update_check: () => ({ status: "none" }),
  smoke_ready: () => null,
  app_version: () => "0.1.0",
  projects_list: () => projects,
  projects_open: byId,
  projects_history: (args) => (byId(args) ? { chat: [], canUndo: false } : null),
  presets_list: () => [{ id: preset.id, name: preset.name, w: preset.w, h: preset.h, orientation: "portrait" }],
  fonts_list: () => [],
  skills_list: () => [],
};

/** 가짜 invoke 본체. 모르는 명령은 기록하고 reject — 캡처가 그 장을 실패로 끝낸다. */
export async function handle(cmd: string, args: unknown): Promise<unknown> {
  probe.calls.push(cmd);
  const fn = handlers[cmd];
  if (!fn) {
    probe.unknown.push(cmd);
    throw new Error(`fake backend: unknown command ${cmd}`);
  }
  return structuredClone(fn(args));
}
