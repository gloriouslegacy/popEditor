import catalog from "../../../src-tauri/src/ai/catalog.json";
import builtinTemplates from "../../../src-tauri/resources/templates/builtin.json";
import cargoToml from "../../../src-tauri/Cargo.toml?raw";
import type { ChatEntry, Design, Preset, ProjectMeta, TextLayout } from "../../../src/domain";
import type { AiOverview, ExportPrep, fonts, ListItem, Opened, presets, projects, settings, SkillRow, TemplateItem, update, Variant } from "../../../src/ipc";
import { en } from "./data.en";
import { ko } from "./data.ko";
import { jobHandlers } from "./jobs";
import { layout } from "./layout";

type ConnRow = settings.ConnRow;

/** 언어별 가짜 데이터(data.<언어>.ts)의 모양. 반환 타입은 src/ipc·domain 타입에 묶여 ipc 가 바뀌면 typecheck 가 깨진다. */
export type GuideData = {
  language: "ko" | "en";
  presets: Preset[];
  projects: { meta: ProjectMeta; design: Design }[];
  /** 내 템플릿(기본 10종은 resources 의 builtin.json 그대로). */
  templates: TemplateItem[];
  usage: Partial<Record<settings.UsageProvider, Pick<settings.UsageRow, "plan" | "fetchedAt" | "windows">>>;
  exportFolder: string;
  /** 생성 결과 시안(fixtures/cafe.<언어>.json), 요청한 수만큼 앞에서. */
  variants: Variant[];
};

/** 캡처가 매 장 읽어 판정하는 기록. 모르는 명령·앱 로그는 여기에만 쌓인다(no-console). `pending` = 아직 답하지 않은 명령 수(캡처가 0 을 기다림). */
export type Probe = { calls: string[]; unknown: string[]; logs: { level: string; msg: string }[]; pending: number };
declare global {
  interface Window {
    __guide: Probe;
  }
}
export const probe: Probe = { calls: [], unknown: [], logs: [], pending: 0 };
window.__guide = probe;

/** `?shot=` — 비면 첫 실행(프로젝트·프리셋·내 템플릿 없음), `cafe` 면 예시를 끝낸 뒤 상태, `fail` 은 cafe 에서 생성이 실패. `?lang=` — 가짜 데이터와 화면 언어 설정. */
const params = new URLSearchParams(location.search);
const shot = params.get("shot") ?? "";
const first = shot === "";
const lang = params.get("lang") ?? "";
const data = ({ ko, en } as Record<string, GuideData | undefined>)[lang];
if (!data) throw new Error(`fake backend: unknown lang ${lang}`);
const appVersion = /^\[package\][^[]*?^version = "([^"]+)"/m.exec(cargoToml)?.[1];
if (!appVersion) throw new Error("fake backend: no [package] version in src-tauri/Cargo.toml");

const EFFORTS: settings.Effort[] = ["low", "medium", "high", "xhigh", "max"];

/** 백엔드 `choice_dto` 와 같은 규칙: 고정 목록(catalog.json) 순서, 강도는 모든 모델이 지원하는 것만, 모델별 강도는 그 모델 항목. */
const choice = (id: keyof typeof catalog, model: string | null, effort: settings.Effort | null): settings.ModelChoice => {
  const list: { id: string; short: string; efforts: string[] }[] = catalog[id];
  return {
    model,
    cliDefault: true,
    effort,
    models: list.map((m) => m.id),
    efforts: EFFORTS.filter((e) => list.length > 0 && list.every((m) => m.efforts.includes(e))),
    shorts: Object.fromEntries(list.map((m) => [m.id, m.short])),
    effortsByModel: Object.fromEntries(list.map((m) => [m.id, EFFORTS.filter((e) => m.efforts.includes(e))])),
  };
};

const SUBS = ["claude", "codex", "agy"] as const;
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
  choice: choice(id, null, null),
  ...over,
});

const sub = (id: settings.SubId, state: keyof typeof LAMP, over: Partial<ConnRow> = {}): ConnRow => {
  const on = state === "connected";
  return row(id, { group: "sub", transport: "cli", state, lamp: LAMP[state], auto: on, direct: on, ...over });
};

// 키는 가짜 끝 4자리만(실제 키 없음).
const conns: ConnRow[] = [
  sub("claude", "connected", { choice: choice("claude", "claude-sonnet-5-5", "high") }),
  sub("codex", "loginNeeded"),
  sub("agy", "notInstalled"),
  row("anthropic", { keyLast4: "ab12", direct: true, choice: choice("anthropic", "claude-sonnet-5-5", "high") }),
  row("openai", { choice: choice("openai", null, "low") }),
  row("google", { choice: choice("google", null, "low") }),
  row("openrouter", { group: "free", imageInput: false }),
];

const overview: AiOverview = {
  order: [...SUBS],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  general: { theme: "light", chatFont: "medium", spellcheck: true, autoUpdate: false, language: data.language },
  modelsFailed: [],
  conns,
  disabled: [],
  auto: "claude",
  connBadge: { state: "conn", dots: SUBS.map((id, i) => ({ id, lamp: conns[i].lamp ?? "gray" })) },
  keyLocked: false,
};

const orientation = (w: number, h: number): TemplateItem["orientation"] => (w > h ? "landscape" : w < h ? "portrait" : "square");

/** 내장 폰트(resources/fonts). `file` = 파일 이름 앞부분. */
const builtinFont = (family: string, file: string, weights: [number, string][]): fonts.FontFamily => ({
  family,
  weights: weights.map(([w]) => w),
  source: "builtin",
  files: weights.map(([weight, style]) => ({ weight, asset: `builtin-fonts/${file}-${style}.otf` })),
});
const FONTS = [
  builtinFont("Pretendard", "Pretendard", [[400, "Regular"], [500, "Medium"], [700, "Bold"], [900, "Black"]]),
  builtinFont("Noto Sans KR", "NotoSansKR", [[400, "Regular"], [700, "Bold"]]),
];

/** 기본 스킬 4종(resources/skills, 앞머리 그대로 — 부를 때만·생성과 수정). 제목·설명 글은 화면이 문구 키로 만든다. */
const SKILLS: SkillRow[] = (
  [
    ["copy-polish", "COPY_POLISH", "Makes poster and banner copy short and clear.", 2200],
    ["sale-copy", "SALE_COPY", "Writes sale copy that shows the discount, dates, and terms at a glance.", 2400],
    ["event-notice", "EVENT_NOTICE", "Covers the event name, date and time, place, and how to join.", 2100],
    ["english-polish", "ENGLISH_POLISH", "Makes English copy in a design natural and correct.", 1850],
  ] as const
).map(([name, key, description, bodyBytes]): SkillRow => ({
  name,
  title: name,
  titleKey: `L_SKILL_BUILTIN_${key}_TITLE`,
  description,
  descriptionKey: `L_SKILL_BUILTIN_${key}_DESC`,
  when: "manual",
  where: ["generate", "edit"],
  enabled: true,
  builtin: true,
  bodyBytes,
}));

/** 생성 화면에서 고른 시안은 여기 맨 앞에 더해져 편집기가 연다. */
const projectList: GuideData["projects"] = first ? [] : [...data.projects];
const presetList = first ? [] : data.presets;
const CREATED_ID = "c0ffee00000000e4";
const NOW = "2026-12-16T10:30:00+09:00";

/** 백엔드 projects_create 처럼 첨부를 자산 목록에 옮기고, 이름은 프롬프트 앞 20자. */
function createProject({ request }: { request: projects.CreateRequest }): ProjectMeta {
  const meta: ProjectMeta = {
    v: 1,
    id: CREATED_ID,
    name: [...request.prompt.trim()].slice(0, 20).join(""),
    createdAt: NOW,
    updatedAt: NOW,
    presetSourceId: request.preset.id,
    preset: request.preset,
    templateId: request.templateId,
    lastProvider: request.provider,
    assets: Object.fromEntries(request.attachments.map(({ key, ...info }) => [key, info])),
    attachments: request.attachments.map((a) => a.key),
  };
  projectList.unshift({ meta, design: request.design });
  return meta;
}

/** 프로젝트 id → 대화 기록(이 페이지 안에서만). */
const chats = new Map<string, ChatEntry[]>();

/** 백엔드 projects_record_edit 처럼: 기록 한 줄을 더하고, 성공이면 시안을 수정 뒤 값으로. */
function recordEdit(p: GuideData["projects"][number], record: projects.EditRecord) {
  const entry: ChatEntry =
    record.result === "ok"
      ? { at: NOW, user: record.user, provider: record.provider, result: "ok", summary: record.summary }
      : { at: NOW, ...record };
  if (record.result === "ok") p.design = record.after;
  chats.set(p.meta.id, [...(chats.get(p.meta.id) ?? []), entry]);
}

/** 프로젝트 명령의 인자 이름은 `id`, 출력 명령은 `projectId`. */
const find = (args: unknown) => {
  const { id, projectId } = args as { id?: string; projectId?: string };
  return projectList.find((p) => p.meta.id === (id ?? projectId));
};

/** 명령 이름 → 처리 함수. 백엔드 serde 모양 그대로(원천은 src/ipc 묶음 파일의 타입). */
const handlers: Record<string, (args: unknown) => unknown> = {
  settings_get: (): AiOverview => overview,
  settings_refresh_models: (): AiOverview => overview,
  settings_usage: (args): settings.UsageRow => {
    const provider = (args as { provider: settings.UsageProvider }).provider;
    return { provider, windows: [], plan: null, fetchedAt: null, ...data.usage[provider], error: null, deferred: false, hidden: false };
  },
  update_check: (): update.UpdateCheck => ({ status: "none" }),
  smoke_ready: () => null,
  app_version: () => appVersion,
  projects_list: (): ListItem[] => projectList.map(({ meta }) => ({ id: meta.id, meta })),
  projects_open: (args): Opened | null => find(args) ?? null,
  projects_history: (args): projects.History | null => {
    const p = find(args);
    const chat = (p && chats.get(p.meta.id)) ?? [];
    return p ? { chat, canUndo: chat.some((c) => c.result === "ok") } : null;
  },
  projects_create: (args): ProjectMeta => createProject(args as { request: projects.CreateRequest }),
  projects_save_design: (args): ProjectMeta | null => {
    const p = find(args);
    if (p) p.design = (args as { design: Design }).design;
    return p?.meta ?? null;
  },
  projects_record_edit: (args): ProjectMeta | null => {
    const p = find(args);
    if (p) recordEdit(p, (args as { record: projects.EditRecord }).record);
    return p?.meta ?? null;
  },
  presets_list: (): presets.PresetSummary[] => presetList.map(({ id, name, w, h }) => ({ id, name, w, h, orientation: orientation(w, h) })),
  presets_get: (args): Preset | null => presetList.find((p) => p.id === (args as { id: string }).id) ?? null,
  presets_validate: (args): presets.ValidateResult => {
    const p = (args as { preset: Preset }).preset;
    const fileNameExample = p.fileNamePattern.replace("{project}", "{p}").replace("{preset}", p.name).replace("{n}", "1");
    return { errors: [], warnings: [], fileNameExample };
  },
  fonts_list: (): fonts.FontFamily[] => FONTS,
  fonts_layout: (args): Promise<TextLayout[]> => layout((args as { texts: fonts.TextInput[] }).texts, FONTS),
  skills_list: (): SkillRow[] => SKILLS,
  templates_list: (): TemplateItem[] => [
    ...(builtinTemplates as { id: string; name: string; design: Design }[]).map(({ id, name, design }) => ({
      id,
      name,
      orientation: orientation(design.canvas.w, design.canvas.h),
      builtin: true,
      design,
    })),
    ...(first ? [] : data.templates),
  ],
  assets_clear_tmp: () => null,
  export_prepare: (args): ExportPrep | null => {
    const p = find(args);
    if (!p) return null;
    const { name, preset } = p.meta;
    const folder = { path: data.exportFolder, reverted: false };
    return { name, w: preset.w, h: preset.h, formats: preset.outputs, dpi: preset.dpi, jpgQuality: 90, folder, warnings: [] };
  },
  ...jobHandlers(data, (id) => presetList.find((p) => p.id === id), shot === "fail"),
};

/** 가짜 invoke 본체. 모르는 명령은 기록하고 reject — 캡처가 그 장을 실패로 끝낸다. */
export async function handle(cmd: string, args: unknown): Promise<unknown> {
  probe.calls.push(cmd);
  const fn = handlers[cmd];
  if (!fn) {
    probe.unknown.push(cmd);
    throw new Error(`fake backend: unknown command ${cmd}`);
  }
  probe.pending++;
  try {
    return structuredClone(await fn(args));
  } finally {
    probe.pending--;
  }
}
