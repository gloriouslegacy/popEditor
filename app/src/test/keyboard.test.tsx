// T21.3 키보드만으로 모든 버튼·메뉴 — 화면마다 Tab 으로 닿는지, 메뉴는 Enter 로 열고 ↑↓·Enter·Esc(단추로 복귀), 모델 메뉴는 →←(T21.10).
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basicDesign from "../../shared/fixtures/design/v1/basic.json";
import basicProject from "../../shared/fixtures/project/v1/basic.json";
import type { Design, ProjectMeta } from "../domain";
import { app, assets, exporter, fonts, presets, projects, settings, skills, templates, update, type ListItem } from "../ipc";
import { CLAUDE_CHOICE, makeOverview, subConn, subConns } from "../ipc/overview.testkit";
import { EditorScreen } from "../features/editor";
import { ExportScreen } from "../features/export";
import { GenerateScreen } from "../features/generate";
import { HomeScreen } from "../features/home";
import { PresetsScreen } from "../features/presets";
import { ProjectsScreen } from "../features/projects";
import { loadAiOverview, SettingsWindow } from "../features/settings";
import { format } from "../ui/messages";

vi.mock("../ipc", async (importOriginal) => {
  const real = await importOriginal<typeof import("../ipc")>();
  // 값을 정하지 않은 명령은 끝나지 않는 요청으로 둔다(화면은 기다리는 상태로 머묾).
  const fake = (ns: object) => Object.fromEntries(Object.keys(ns).map((k) => [k, vi.fn(() => new Promise(() => {}))]));
  const groups = ["app", "update", "smoke", "fonts", "presets", "settings", "jobs", "assets", "templates", "projects", "skills", "exporter", "log"] as const;
  return { ...real, ...Object.fromEntries(groups.map((g) => [g, fake(real[g])])) };
});

const META = basicProject as unknown as ProjectMeta;
const ID = META.id;
const OPENED = { meta: META, design: basicDesign as Design };
const ITEM: ListItem = { id: ID, meta: META };
const PRESET_ROW: presets.PresetSummary = { id: META.preset.id, name: META.preset.name, w: 1080, h: 1920, orientation: "portrait" };
const KEY_ROW: settings.ConnRow = { ...subConn("claude"), id: "anthropic", group: "key", transport: "http", state: null, lamp: null, keyLast4: "abcd" };
const OV = makeOverview({
  ...subConns(subConn("claude", { choice: CLAUDE_CHOICE }), subConn("codex"), subConn("agy", { state: "loginNeeded" }), KEY_ROW),
  default: "claude",
});
const SKILL: skills.SkillRow = { name: "brand-tone", title: "brand-tone", description: "", when: "manual", where: ["generate", "edit"], enabled: true, builtin: false, bodyBytes: 1 };

const user = userEvent.setup();
const navigate = vi.fn();

beforeAll(async () => {
  vi.stubGlobal("ResizeObserver", class {
    observe() {}
    disconnect() {}
  });
  vi.mocked(settings.get).mockResolvedValue(OV);
  await loadAiOverview();
});

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(settings.get).mockResolvedValue(OV);
  vi.mocked(settings.refreshModels).mockResolvedValue(OV);
  vi.mocked(settings.recheck).mockResolvedValue(OV);
  vi.mocked(projects.list).mockResolvedValue([ITEM]);
  vi.mocked(projects.open).mockResolvedValue(OPENED);
  vi.mocked(projects.history).mockResolvedValue({ chat: [], canUndo: false });
  vi.mocked(presets.list).mockResolvedValue([PRESET_ROW]);
  vi.mocked(presets.get).mockResolvedValue(META.preset);
  vi.mocked(presets.validate).mockResolvedValue({ errors: [], warnings: [], fileNameExample: null });
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
  vi.mocked(exporter.prepare).mockResolvedValue({
    name: META.name,
    w: 1080,
    h: 1920,
    formats: ["png", "pdf"],
    dpi: 150,
    jpgQuality: 90,
    folder: { path: "/out", reverted: false },
    warnings: [],
  });
  vi.mocked(skills.list).mockResolvedValue([SKILL]);
  vi.mocked(app.version).mockResolvedValue("0.0.1");
});

/** 접근성 이름(없으면 글자) — 닿지 못한 요소를 실패 메시지에 보이려고. */
const nameOf = (el: Element) => el.getAttribute("aria-label") ?? el.textContent ?? el.tagName;

/** 문서 처음부터 Tab 만 눌러 지나간 요소. `target` 에 닿거나 한 바퀴 돌면 멈춘다. */
async function tab(target?: Element) {
  (document.activeElement as HTMLElement | null)?.blur();
  const stops: Element[] = [];
  while (stops.length < 300) {
    await user.tab();
    const at = document.activeElement!;
    if (at === document.body || stops.includes(at)) break;
    stops.push(at);
    if (at === target) break;
  }
  return stops;
}

async function tabTo(el: Element) {
  await tab(el);
  expect(el).toHaveFocus();
}

/** 쓸 수 있는 컨트롤(꺼짐·`hidden` 안·roving tabindex -1·같은 묶음의 안 고른 라디오 제외). */
const CONTROLS = "button, input, select, textarea, a[href], [tabindex]";
const controls = () =>
  [...document.body.querySelectorAll<HTMLElement>(CONTROLS)].filter(
    (el) =>
      !el.matches(":disabled") &&
      !el.closest("[hidden]") &&
      !(el.getAttribute("tabindex") ?? "").startsWith("-") &&
      !(el instanceof HTMLInputElement && el.type === "radio" && !el.checked),
  );

/** Tab 만으로 `must`(그 화면 주요 단추)와 쓸 수 있는 컨트롤 모두에 닿는다. */
async function expectTabAll(...must: Element[]) {
  const stops = await tab();
  expect([...must, ...controls()].filter((el) => !stops.includes(el)).map(nameOf)).toEqual([]);
}

/** 그 메뉴 자신의 항목(안에 든 하위 메뉴 항목 빼고). */
const items = (menu: Element) => [...menu.querySelectorAll<HTMLElement>("[role^=menuitem]")].filter((el) => el.closest("[role=menu]") === menu);
const itemOf = (menu: Element, key: string) => items(menu).find((el) => el.textContent?.includes(format(key)))!;

/** Tab 으로 단추까지 가서 Enter 로 연다. 포커스는 메뉴 항목. */
async function openWithEnter(btn: HTMLElement) {
  await tabTo(btn);
  await user.keyboard("{Enter}");
  expect(btn).toHaveAttribute("aria-expanded", "true");
  const menu = document.getElementById(btn.getAttribute("aria-controls") ?? "")!;
  expect(menu).toHaveAttribute("role", "menu");
  expect(items(menu)).toContain(document.activeElement);
  return menu;
}

async function arrowTo(menu: Element, item: HTMLElement) {
  for (let i = 0; i < items(menu).length && document.activeElement !== item; i++) await user.keyboard("{ArrowDown}");
  expect(item).toHaveFocus();
}

/** Enter 로 열고 ↓·↑ 로 다음·처음 항목, Esc 로 닫으면 단추로 포커스가 돌아온다. */
async function expectMenuKeys(btn: HTMLElement) {
  const menu = await openWithEnter(btn);
  const list = items(menu);
  const start = list.indexOf(document.activeElement as HTMLElement);
  await user.keyboard("{ArrowDown}");
  expect(list[(start + 1) % list.length]).toHaveFocus();
  await user.keyboard("{ArrowUp}");
  expect(list[start]).toHaveFocus();
  await user.keyboard("{Escape}");
  expect(btn).toHaveAttribute("aria-expanded", "false");
  expect(btn).toHaveFocus();
}

/** Enter 로 열고 ↓ 로 `key` 항목까지 가서 Enter — 메뉴가 닫힌다. */
async function pickWithKeys(btn: HTMLElement, key: string) {
  const menu = await openWithEnter(btn);
  await arrowTo(menu, itemOf(menu, key));
  await user.keyboard("{Enter}");
  expect(menu).not.toBeInTheDocument();
}

const byKey = (key: string, params?: Record<string, string>) => screen.getByRole("button", { name: format(key, params) });
/** AI 고르기 단추(이름 `<연결|모델·추론 강도>: <보이는 글자>`). */
const pickBtn = (key: string) => screen.getByRole("button", { name: (n) => n.startsWith(`${format(key)}: `) });

/** 연결 메뉴·모델 메뉴(T21.9·T21.10): ↑↓·Esc, 모델 메뉴 → 강도 하위 열기·← 닫기·하위 Esc·Enter 고르기. */
async function expectAiPickKeys() {
  await expectMenuKeys(pickBtn("L_AIP_CONN"));
  const model = pickBtn("L_AIP_MODEL");
  await expectMenuKeys(model);

  const menu = await openWithEnter(model);
  const row = itemOf(menu, "L_AI_EFFORT");
  await arrowTo(menu, row);
  await user.keyboard("{ArrowRight}");
  expect(row).toHaveAttribute("aria-expanded", "true");
  const sub = document.getElementById(row.getAttribute("aria-controls") ?? "")!;
  expect(items(sub)[0]).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(items(sub)[1]).toHaveFocus();
  await user.keyboard("{ArrowLeft}");
  expect(row).toHaveFocus();
  expect(sub).not.toBeInTheDocument();
  await user.keyboard("{ArrowRight}");
  await user.keyboard("{Escape}");
  expect(row).toHaveFocus();
  expect(model).toHaveAttribute("aria-expanded", "true");
  await user.keyboard("{ArrowRight}");
  await user.keyboard("{Enter}");
  expect(model).toHaveFocus();
  expect(model).toHaveAttribute("aria-expanded", "false");
  expect(model.getAttribute("aria-label")).toContain(format("L_AI_EFFORT_LOW"));

  await pickWithKeys(pickBtn("L_AIP_CONN"), "L_CONN_MANAGE");
  expect(navigate).toHaveBeenCalledWith("settings");
}

describe("T21.3 홈", () => {
  it("Tab 으로 새 시안·작업 흐름·전체 보기·최근 프로젝트 카드에 닿는다", async () => {
    render(<HomeScreen title={format("L_SCREEN_HOME")} navigate={navigate} />);
    const card = await screen.findByTestId(`recent-${ID}`);
    await expectTabAll(byKey("L_HOME_NEW"), byKey("L_PROJECTS_ALL"), card);
  });
});

describe("T21.3 프로젝트", () => {
  const search = () => screen.getByRole("searchbox", { name: format("L_PROJECTS_SEARCH") });

  it("Tab 으로 검색 칸·정렬 상자·새 시안·카드·⋯ 에 닿고, ⋯ 메뉴는 Enter·↑↓·Esc, Enter 로 이름 바꾸기", async () => {
    render(<ProjectsScreen title={format("L_SCREEN_PROJECTS")} navigate={navigate} />);
    const card = await screen.findByTestId(`proj-${ID}`);
    const more = within(card).getByRole("button", { name: format("L_ITEM_MORE", { name: META.name }) });
    const sort = screen.getByRole("combobox", { name: format("L_PROJECTS_SORT") });
    await expectTabAll(search(), sort, screen.getByTestId("newProj"), within(card).getByTestId("open"), more);
    await expectMenuKeys(more);
    await pickWithKeys(more, "L_RENAME");
    expect(screen.getByTestId("renameDlg")).toBeInTheDocument();
  });

  it("T25.5 검색 결과 0개면 Tab 으로 검색 지우기에 닿고, Enter 로 칸을 비우고 칸으로 돌아간다", async () => {
    render(<ProjectsScreen title={format("L_SCREEN_PROJECTS")} navigate={navigate} />);
    await screen.findByTestId(`proj-${ID}`);
    await tabTo(search());
    await user.keyboard("zzz");
    const clear = byKey("L_PROJECTS_SEARCH_CLEAR");
    await tabTo(clear);
    await user.keyboard("{Enter}");
    expect(search()).toHaveValue("");
    expect(search()).toHaveFocus();
    expect(screen.getByTestId(`proj-${ID}`)).toBeInTheDocument();
  });
});

describe("T21.3 프리셋", () => {
  it("Tab 으로 새 프리셋·목록·저장·복제·삭제·탭에 닿고, 탭은 →, 폰트 고르기는 Enter·Esc", async () => {
    render(<PresetsScreen title={format("L_SCREEN_PRESETS")} />);
    const save = await screen.findByTestId("save");
    const tabs = screen.getAllByRole("tab");
    const picked = tabs.find((t) => t.getAttribute("aria-selected") === "true")!;
    await expectTabAll(screen.getByTestId("add"), screen.getByTestId("del"), screen.getByTestId("dup"), save, picked);

    await tabTo(picked);
    await user.keyboard("{ArrowRight}");
    const next = tabs[(tabs.indexOf(picked) + 1) % tabs.length];
    expect(next).toHaveFocus();
    expect(next).toHaveAttribute("aria-selected", "true");

    const font = screen.getByTestId("brand").querySelector<HTMLElement>("[aria-haspopup=dialog]")!;
    await tabTo(font);
    await user.keyboard("{Enter}");
    expect(font).toHaveAttribute("aria-expanded", "true");
    await user.keyboard("{Escape}");
    expect(font).toHaveAttribute("aria-expanded", "false");
    expect(font).toHaveFocus();
  });
});

describe("T21.3 시안 생성", () => {
  const renderScreen = async () => {
    render(<GenerateScreen title={format("L_SCREEN_GENERATE")} navigate={navigate} />);
    await waitFor(() => expect(pickBtn("L_AIP_MODEL")).toBeEnabled());
  };

  it("Tab 으로 접기·프롬프트·첨부 +·보내기·연결·모델에 닿는다(프롬프트를 쓰면 보내기가 켜짐)", async () => {
    await renderScreen();
    const prompt = screen.getByLabelText(format("L_FIELD_PROMPT"));
    await tabTo(prompt);
    await user.keyboard("spring");
    await expectTabAll(
      byKey("L_AIP_FOLD"),
      prompt,
      byKey("L_AIP_ATTACH"),
      byKey("L_GEN_SUBMIT"),
      pickBtn("L_AIP_CONN"),
      pickBtn("L_AIP_MODEL"),
    );
  });

  it("첨부 + 메뉴: Enter·↑↓·Esc, Enter 로 클립보드에서 붙여넣기", async () => {
    await renderScreen();
    await expectMenuKeys(byKey("L_AIP_ATTACH"));
    await pickWithKeys(byKey("L_AIP_ATTACH"), "L_ATTACH_PASTE");
    expect(assets.paste).toHaveBeenCalledOnce();
  });

  it("연결 메뉴·모델 메뉴 키보드(T21.10 →←Esc)", async () => {
    await renderScreen();
    await expectAiPickKeys();
  });
});

describe("T21.3 편집기", () => {
  const renderScreen = async () => {
    render(<EditorScreen title={format("L_SCREEN_EDITOR")} projectId={ID} navigate={navigate} />);
    await screen.findByRole("heading", { name: META.name });
    await waitFor(() => expect(pickBtn("L_AIP_MODEL")).toBeEnabled());
  };

  it("Tab 으로 도구 줄(편집 패널·템플릿 저장·출력)·접기·요소 목록·대화 입력·연결·모델에 닿는다", async () => {
    await renderScreen();
    await expectTabAll(
      screen.getByTestId("sideToggle"),
      screen.getByTestId("saveTpl"),
      screen.getByTestId("toExport"),
      byKey("L_AIP_FOLD"),
      screen.getByLabelText(format("L_FIELD_EDIT_MESSAGE")),
      pickBtn("L_AIP_CONN"),
      pickBtn("L_AIP_MODEL"),
    );
  });

  it("연결 메뉴·모델 메뉴 키보드(T21.10 →←Esc)", async () => {
    await renderScreen();
    await expectAiPickKeys();
  });
});

describe("T21.3 출력", () => {
  it("Tab 으로 편집으로 돌아가기·폴더 바꾸기·형식·인쇄·내보내기에 닿는다", async () => {
    render(<ExportScreen title={format("L_SCREEN_EXPORT")} projectId={ID} navigate={navigate} />);
    const go = await screen.findByTestId("go");
    await waitFor(() => expect(go).toBeEnabled());
    await expectTabAll(screen.getByTestId("back"), screen.getByTestId("pickFolder"), screen.getByTestId("print"), go);
  });
});

describe("T21.3 설정 창", () => {
  const onClose = vi.fn();
  const renderWindow = (section: "ai" | "skills" | "general" | "about") =>
    render(<SettingsWindow open section={section} onClose={onClose} onUpdateFound={vi.fn()} />);
  const nav = () => within(screen.getByRole("navigation", { name: format("L_SETTINGS_NAV") }));

  it("절 목록은 Tab·Enter 로 옮기고, Esc 로 창을 닫는다", async () => {
    renderWindow("ai");
    const skillsTab = nav().getByRole("button", { name: format("L_SETTINGS_SKILLS") });
    await tabTo(skillsTab);
    await user.keyboard("{Enter}");
    expect(skillsTab).toHaveAttribute("aria-current", "page");
    expect(await screen.findByTestId("skillsSection")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("AI: Tab 으로 닫기·절 목록·기본 AI·다시 확인·구독 주 버튼·⋯·키 ⋯ 에 닿는다", async () => {
    renderWindow("ai");
    const ai = await screen.findByTestId("aiSection");
    const menus = [...ai.querySelectorAll<HTMLElement>("[aria-haspopup=menu]")];
    expect(menus).toHaveLength(4);
    await expectTabAll(
      screen.getByTestId("close"),
      ...nav().getAllByRole("button"),
      within(screen.getByTestId("defaultAi")).getByRole("combobox"),
      screen.getByTestId("recheck"),
      screen.getByTestId("main_claude"),
      ...menus,
    );
  });

  it("AI: 구독 ⋯ 은 Enter·↑↓·Esc, Enter 로 다시 확인", async () => {
    renderWindow("ai");
    const more = (await screen.findByTestId("sub_claude")).querySelector<HTMLElement>("[aria-haspopup=menu]")!;
    await expectMenuKeys(more);
    await pickWithKeys(more, "L_AI_RECHECK");
    expect(settings.recheck).toHaveBeenCalledOnce();
    expect(more).toHaveFocus();
  });

  it("AI: 키 ⋯ 은 Enter·↑↓·Esc, Enter 로 키 삭제 확인", async () => {
    renderWindow("ai");
    const card = await screen.findByTestId("keyCard_anthropic");
    const more = card.querySelector<HTMLElement>("[aria-haspopup=menu]")!;
    await expectMenuKeys(more);
    await pickWithKeys(more, "L_KEY_DELETE_MENU");
    expect(within(card).getByTestId("keyDelYes_anthropic")).toBeInTheDocument();
  });

  it("스킬: Tab 으로 새 스킬·가져오기·검색·켜기·⋯ 에 닿고, 가져오기·⋯ 는 Enter·↑↓·Esc, Enter 로 붙여넣기 창", async () => {
    renderWindow("skills");
    const row = await screen.findByTestId(`skill_${SKILL.name}`);
    const rowMore = within(row).getByRole("button", { name: format("L_SKILL_MORE_ITEM", { title: SKILL.title }) });
    const add = byKey("L_SKILL_ADD");
    await expectTabAll(byKey("L_SKILL_NEW"), add, screen.getByLabelText(format("L_SKILL_SEARCH")), rowMore);
    await expectMenuKeys(rowMore);
    await expectMenuKeys(add);
    await pickWithKeys(add, "L_SKILL_ADD_PASTE");
    expect(await screen.findByTestId("skillImport_paste")).toBeInTheDocument();
  });

  it("일반: Tab 으로 테마·화면 언어·글자 크기·맞춤법 검사에 닿는다", async () => {
    renderWindow("general");
    const general = await screen.findByTestId("generalSection");
    await expectTabAll(
      ...within(general).getAllByRole("radio", { checked: true }),
      within(general).getByLabelText(format("L_GENERAL_LANGUAGE")),
      within(general).getByRole("switch", { name: format("L_GENERAL_SPELLCHECK") }),
    );
  });

  it("정보: Tab 으로 지금 확인·자동 확인·소스 코드에 닿고, Enter 로 지금 확인", async () => {
    renderWindow("about");
    const about = await screen.findByTestId("aboutSection");
    const check = within(about).getByRole("button", { name: format("L_ABOUT_CHECK") });
    await expectTabAll(
      check,
      within(about).getByRole("switch", { name: format("L_ABOUT_AUTO_UPDATE") }),
      within(about).getByRole("button", { name: format("L_ABOUT_SOURCE_LINK") }),
    );
    await tabTo(check);
    await user.keyboard("{Enter}");
    expect(update.check).toHaveBeenCalledOnce();
  });
});
