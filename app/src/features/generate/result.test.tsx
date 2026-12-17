import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { AppError, assets, fonts, jobs, log, presets, projects, settings, templates, type JobEvent, type Opened, type ProviderRef, type Variant } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { format, setLanguage } from "../../ui/messages";
import { loadAiOverview } from "../settings";
import { FailPanel } from "./FailPanel";
import { GenerateScreen } from "./index";
import { ResultEmpty } from "./ResultGallery";
import { usePicked } from "./resultStore";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn() },
  templates: { list: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  assets: { import: vi.fn(), retainTmp: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
  projects: { create: vi.fn(), open: vi.fn() },
  settings: { get: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const SUMMARY: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const PHOTO = `${"ab".repeat(32)}.png`;
const LOGO = `${"cd".repeat(32)}.png`;
const PRESET = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, brand: { logos: [LOGO] } } as unknown as Preset;
const user = userEvent.setup({ applyAccept: false });
const navigate = vi.fn();
const generateMock = vi.mocked(jobs.generate);
const createMock = vi.mocked(projects.create);
const openMock = vi.mocked(projects.open);

/** 사진 자리 = 첨부, 로고 자리 = 프리셋 로고. 제목 글자를 바꾸면 레이아웃 메모 키가 달라진다. */
function designOf(title: string): Design {
  const d = structuredClone(basic) as Design;
  d.elements = d.elements.map((el) => {
    if (el.kind === "image") return { ...el, src: el.role === "logo" ? LOGO : PHOTO };
    return el.kind === "text" && el.role === "title" ? { ...el, text: title } : el;
  });
  return d;
}
const variant = (title: string, extra: Partial<Variant> = {}): Variant => ({
  design: designOf(title),
  templateId: "builtin-sale-portrait",
  templateName: "세일 세로",
  warnings: [],
  imageAsText: false,
  ...extra,
});

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
  vi.mocked(presets.list).mockResolvedValue(SUMMARY);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  // "漢" 이 든 글자만 대체 폰트로 그렸다고 답한다.
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map((t) => ({ lines: [], contentHeight: 0, fallback: t.content.includes("漢") })));
  vi.mocked(assets.import).mockImplementation(async (f) => ({ key: PHOTO, name: f.name, mime: "image/png", w: 800, h: 600 }));
  vi.mocked(assets.retainTmp).mockResolvedValue(null);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  createMock.mockResolvedValue({ id: "proj1" } as ProjectMeta);
  openMock.mockResolvedValue({} as Opened);
});

const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const cards = () => screen.queryAllByTestId("variant");
const result = () => screen.getByTestId("result");
const editButton = () => within(result()).getByTestId("edit");

/** 사진 1장 첨부 → 프롬프트 → 시안 만들기 → started → done. */
async function generate(designs: Variant[], requested = designs.length) {
  const view = render(<GenerateScreen title="시안 생성" navigate={navigate} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await user.upload(screen.getByTestId("fileInput"), new File(["x"], "coat_model.jpg"));
  await waitFor(() => expect(screen.getByRole("button", { name: "사진 첨부" })).toHaveAttribute("aria-disabled", "false"));
  await user.type(screen.getByLabelText("프롬프트"), "봄 시즌 세일 30% 세로형");
  await user.click(screen.getByRole("button", { name: "시안 만들기" }));
  await waitFor(() => expect(generateMock).toHaveBeenCalled());
  emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
  emit({ type: "done", requested, provider: CLAUDE, preset: PRESET, designs });
  return view;
}

describe("T5.1(화면) 3안 정상", () => {
  it("카드 3장에 이름·템플릿·제공자·미리보기, 결과 문구, 포커스는 첫 카드", async () => {
    await generate([variant("봄 세일 A"), variant("봄 세일 B"), variant("봄 세일 C")]);
    expect(cards()).toHaveLength(3);
    expect(cards().map((c) => c.querySelector("b")?.textContent)).toEqual(["A안", "B안", "C안"]);
    expect(cards()[0]).toHaveTextContent("템플릿: 세일 세로");
    expect(cards()[0]).toHaveTextContent("제공자: Claude");
    expect(within(result()).getByTestId("rinfo")).toHaveTextContent("시안 3개를 만들었습니다.");
    expect(screen.getByTestId("state")).toHaveTextContent("시안 3개를 만들었습니다.");
    expect(cards()[0]).toHaveFocus();
    expect(screen.queryByText("필수 문구 누락")).toBeNull();
  });

  it("이미지 주소: 첨부는 tmp, 프리셋 로고는 preset 영역", async () => {
    await generate([variant("주소")]);
    const hrefs = [...cards()[0].querySelectorAll("image")].map((i) => i.getAttribute("href"));
    expect(hrefs).toEqual([`popasset://localhost/tmp/${PHOTO}`, `popasset://localhost/preset/${LOGO}`]);
  });
});

describe("T5.5(화면) 3안 중 1안 실패", () => {
  it("성공한 2장만 보이고 `3개 중 2개를 만들었습니다`", async () => {
    await generate([variant("부분 A"), variant("부분 B")], 3);
    expect(cards()).toHaveLength(2);
    expect(within(result()).getByTestId("rinfo")).toHaveTextContent("3개 중 2개를 만들었습니다");
  });
});

describe("T5.6(화면) 경고 배지 3종", () => {
  it("필수 문구 누락·안전 여백 침범은 시안 경고로, 대체 폰트는 레이아웃 결과로", async () => {
    await generate([
      variant("배지 A", { warnings: [{ kind: "requiredMissing", text: "본관 1F" }, { kind: "requiredMissing", text: "정가" }] }),
      variant("배지 B", { warnings: [{ kind: "safeMargin", id: "c0ffee01" }] }),
      variant("漢字 세일"),
    ]);
    const [a, b, c] = cards();
    expect(within(a).getAllByText("필수 문구 누락")).toHaveLength(1);
    expect(within(a).queryByText("안전 여백 침범")).toBeNull();
    expect(within(b).getByText("안전 여백 침범")).toBeInTheDocument();
    await waitFor(() => expect(within(c).getByText("대체 폰트")).toBeInTheDocument());
    expect(within(a).queryByText("대체 폰트")).toBeNull();
    expect(c.querySelector("svg")).not.toBeNull();
  });
});

describe("T5.4(화면) 이미지 미지원 → 텍스트 대체", () => {
  it("imageAsText 인 카드에 `이미지는 설명으로 전달됨`", async () => {
    await generate([variant("대체 A", { imageAsText: true }), variant("대체 B")]);
    expect(cards()[0]).toHaveTextContent("이미지는 설명으로 전달됨");
    expect(cards()[1]).not.toHaveTextContent("이미지는 설명으로 전달됨");
  });
});

describe("결과 묶음 접근성·빈 화면", () => {
  it("만들기 전에도 읽어 주는 줄이 있고 비었을 때는 시각적으로만 숨긴다", async () => {
    await generate([variant("live A")]);
    const live = within(result()).getByTestId("creating");
    expect(live).toHaveAttribute("aria-live", "polite");
    expect(live).toBeEmptyDOMElement();
    expect(live.className).toMatch(/vh/);
  });

  it("폰트 목록 전(layout 없음)에는 빈 화면 대신 결과 상태 줄을 보인다", async () => {
    vi.mocked(fonts.list).mockReturnValue(new Promise(() => {}));
    await generate([variant("대기 A"), variant("대기 B")]);
    expect(screen.queryByTestId("result")).toBeNull();
    const state = screen.getByTestId("state");
    expect(state).toHaveTextContent("시안 2개를 만들었습니다.");
    expect(state.parentElement!.className).not.toMatch(/vh/);
  });
});

describe("T19.1(화면) 카드 누르기 = 선택만", () => {
  const pressed = () => cards().map((c) => c.getAttribute("aria-pressed"));
  const noOpen = () => {
    expect(createMock).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
  };

  it("클릭하면 그 카드만 고르고 다른 카드를 누르면 선택이 옮겨간다, 프로젝트 생성·편집 이동 0회", async () => {
    await generate([variant("선택 A"), variant("선택 B"), variant("선택 C")]);
    expect(pressed()).toEqual(["false", "false", "false"]);
    await user.click(cards()[1]);
    expect(pressed()).toEqual(["false", "true", "false"]);
    expect(cards()[1].className).toMatch(/picked/);
    await user.click(cards()[2]);
    expect(pressed()).toEqual(["false", "false", "true"]);
    expect(cards()[1].className).not.toMatch(/picked/);
    await user.click(cards()[2]);
    expect(pressed()).toEqual(["false", "false", "true"]);
    noOpen();
  });

  it("Enter·Space 도 고르기만 한다", async () => {
    await generate([variant("키 A"), variant("키 B")]);
    expect(cards()[0]).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(pressed()).toEqual(["true", "false"]);
    await user.tab();
    expect(cards()[1]).toHaveFocus();
    await user.keyboard(" ");
    expect(pressed()).toEqual(["false", "true"]);
    noOpen();
  });

  it("선택은 resultStore 에 남아 화면을 다시 그려도 그대로다", async () => {
    const vs = [variant("유지 A"), variant("유지 B")];
    const view = await generate(vs);
    await user.click(cards()[1]);
    view.unmount();
    expect(renderHook(() => usePicked(vs)).result.current).toBe(1);
    noOpen();
  });
});

describe("T19.2(화면) 이 시안으로 편집 → 프로젝트 생성 → 편집기", () => {
  it("선택이 없으면 버튼이 꺼져 있고 고르면 켜진다", async () => {
    await generate([variant("버튼 A"), variant("버튼 B")]);
    expect(editButton()).toHaveTextContent("이 시안으로 편집");
    expect(editButton()).toBeDisabled();
    await user.click(cards()[0]);
    expect(editButton()).toBeEnabled();
    expect(createMock).not.toHaveBeenCalled();
  });

  it("고른 시안·첨부 정보·프롬프트·프리셋으로 create 한 번, 만든 뒤 editor 로", async () => {
    const vs = [variant("선택 A"), variant("선택 B", { templateId: "builtin-new-portrait", templateName: "신상품 세로" })];
    await generate(vs);
    await user.click(cards()[1]);
    await user.click(editButton());
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(createMock).toHaveBeenCalledWith({
      preset: PRESET,
      design: vs[1].design,
      attachments: [{ key: PHOTO, name: "coat_model.jpg", mime: "image/png", w: 800, h: 600 }],
      templateId: "builtin-new-portrait",
      provider: "claude",
      prompt: "봄 시즌 세일 30% 세로형",
    }, "ko");
    await waitFor(() => expect(navigate).toHaveBeenCalledWith("editor", "proj1"));
  });

  it("T14.10(화면) 버튼을 누르는 시점의 화면 언어를 create 에 넘긴다", async () => {
    await generate([variant("언어 A")]);
    await user.click(cards()[0]);
    act(() => setLanguage("en"));
    await user.click(editButton());
    expect(createMock.mock.lastCall?.[1]).toBe("en");
  });

  it("만드는 중에는 버튼을 잠그고 다시 눌러도 한 번만 보낸다", async () => {
    createMock.mockReturnValueOnce(new Promise(() => {}));
    await generate([variant("잠금 A"), variant("잠금 B")]);
    await user.click(cards()[0]);
    // 렌더 전에 두 번 눌러도 한 번만.
    act(() => {
      editButton().click();
      editButton().click();
    });
    expect(editButton()).toBeDisabled();
    await user.click(editButton());
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(within(result()).getByTestId("creating")).toHaveTextContent("프로젝트를 만들고 있습니다.");
    expect(navigate).not.toHaveBeenCalled();
  });

  it("실패하면 결과 묶음에 원인을 보이고 다시 누를 수 있다, AppError 가 아닌 값만 E_IPC 로그", async () => {
    createMock.mockRejectedValueOnce(new AppError("E_SAVE", "projects_create E_SAVE", { path: "projects" }));
    await generate([variant("실패 A"), variant("실패 B")]);
    await user.click(cards()[0]);
    await user.click(editButton());
    const alert = await within(result()).findByTestId("createError");
    expect(alert).toHaveAttribute("role", "alert");
    expect(alert).toHaveTextContent("프로젝트를 만들지 못했습니다.");
    expect(alert).toHaveTextContent("E_SAVE: 저장하지 못했습니다: projects");
    expect(log.error).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
    expect(editButton()).toBeEnabled();
    createMock.mockRejectedValueOnce("boom");
    await user.click(editButton());
    await waitFor(() => expect(within(result()).getByTestId("createError")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (projects_create)"));
    expect(log.error).toHaveBeenCalledWith("generate projects_create E_IPC");
    expect(createMock).toHaveBeenCalledTimes(2);
  });
});

describe("T19.3(화면) 같은 시안은 앞 프로젝트를 열고, 지웠으면 새로 만든다", () => {
  /** 결과를 그리고 index 번 카드로 편집 → 편집기로 간 뒤 화면을 내린다. 같은 시안 배열을 다시 넘기면 목록이 그대로인 것. */
  async function editAt(designs: Variant[], index: number) {
    const before = navigate.mock.calls.length;
    const view = await generate(designs);
    await user.click(cards()[index]);
    await user.click(editButton());
    await waitFor(() => expect(navigate).toHaveBeenCalledTimes(before + 1));
    view.unmount();
    return navigate.mock.lastCall;
  }

  it("A 편집 → 편집기 → 다시 A = 같은 id 로 이동, create 1회·open 1회", async () => {
    const vs = [variant("다시 A"), variant("다시 B")];
    expect(await editAt(vs, 0)).toEqual(["editor", "proj1"]);
    expect(openMock).not.toHaveBeenCalled();
    expect(await editAt(vs, 0)).toEqual(["editor", "proj1"]);
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(openMock).toHaveBeenCalledTimes(1);
    expect(openMock).toHaveBeenCalledWith("proj1");
  });

  it("A 프로젝트를 지웠으면(open → null) 다시 A = 새 create, 그다음 A 는 새 프로젝트를 연다", async () => {
    createMock.mockResolvedValueOnce({ id: "proj1" } as ProjectMeta).mockResolvedValueOnce({ id: "proj2" } as ProjectMeta);
    const vs = [variant("지움 A")];
    await editAt(vs, 0);
    openMock.mockResolvedValueOnce(null);
    expect(await editAt(vs, 0)).toEqual(["editor", "proj2"]);
    expect(createMock).toHaveBeenCalledTimes(2);
    expect(await editAt(vs, 0)).toEqual(["editor", "proj2"]);
    expect(openMock).toHaveBeenLastCalledWith("proj2");
    expect(createMock).toHaveBeenCalledTimes(2);
  });

  it("A 뒤 B = 새 create", async () => {
    createMock.mockResolvedValueOnce({ id: "proj1" } as ProjectMeta).mockResolvedValueOnce({ id: "proj2" } as ProjectMeta);
    const vs = [variant("둘 A"), variant("둘 B")];
    await editAt(vs, 0);
    expect(await editAt(vs, 1)).toEqual(["editor", "proj2"]);
    expect(createMock).toHaveBeenCalledTimes(2);
    expect(createMock.mock.lastCall?.[0].design).toBe(vs[1].design);
    expect(openMock).not.toHaveBeenCalled();
  });

  it("목록이 새 목록으로 바뀐 뒤 A = 새 create", async () => {
    const vs = [variant("교체 A")];
    await editAt(vs, 0);
    await editAt([...vs], 0);
    expect(createMock).toHaveBeenCalledTimes(2);
    expect(openMock).not.toHaveBeenCalled();
  });

  it("open 이 실패하면 create 없이 실패를 보이고 다시 누를 수 있다, AppError 가 아닌 값만 E_IPC 로그", async () => {
    const vs = [variant("열기 실패 A")];
    await editAt(vs, 0);
    openMock.mockRejectedValueOnce(new AppError("E_FILE_BROKEN", "projects_open E_FILE_BROKEN", { file: "project.json" }));
    await generate(vs);
    await user.click(cards()[0]);
    await user.click(editButton());
    const alert = await within(result()).findByTestId("createError");
    expect(alert).toHaveTextContent("project.json: 파일을 읽을 수 없습니다");
    expect(log.error).not.toHaveBeenCalled();
    expect(editButton()).toBeEnabled();
    openMock.mockRejectedValueOnce("boom");
    await user.click(editButton());
    await waitFor(() => expect(within(result()).getByTestId("createError")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (projects_open)"));
    expect(log.error).toHaveBeenCalledWith("generate projects_open E_IPC");
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(navigate).toHaveBeenCalledTimes(1);
  });
});

describe("T19.5(화면) 두 번째 프로젝트에도 첨부 사진", () => {
  it("A 편집 → 편집기 → 돌아와 B 편집 = 두 create 모두 같은 첨부, 입력칸 첨부가 비어도", async () => {
    createMock.mockResolvedValueOnce({ id: "proj1" } as ProjectMeta).mockResolvedValueOnce({ id: "proj2" } as ProjectMeta);
    const vs = [variant("첨부 A"), variant("첨부 B")];
    const view = await generate(vs);
    await user.click(cards()[0]);
    await user.click(editButton());
    await waitFor(() => expect(navigate).toHaveBeenCalledWith("editor", "proj1"));
    view.unmount();
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await waitFor(() => expect(cards()).toHaveLength(2));
    expect(within(screen.getByTestId("attachments")).queryByText("coat_model.jpg")).toBeNull();
    await user.click(cards()[1]);
    await user.click(editButton());
    await waitFor(() => expect(navigate).toHaveBeenCalledWith("editor", "proj2"));
    const photo = [{ key: PHOTO, name: "coat_model.jpg", mime: "image/png", w: 800, h: 600 }];
    expect(createMock.mock.calls.map(([req]) => [req.design, req.attachments])).toEqual([
      [vs[0].design, photo],
      [vs[1].design, photo],
    ]);
  });
});

describe("T19.6(화면) 카드 더블클릭 = 이 시안으로 편집, 키보드로 고르기·편집", () => {
  it("더블클릭하면 그 카드를 고르고 create 1회 → 편집기", async () => {
    const vs = [variant("더블 A"), variant("더블 B")];
    await generate(vs);
    await user.dblClick(cards()[1]);
    expect(cards()[1]).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(navigate).toHaveBeenCalledWith("editor", "proj1"));
    expect(createMock).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ design: vs[1].design }), "ko");
  });

  it("다른 카드를 고른 뒤라도 더블클릭한 카드로 만든다", async () => {
    const vs = [variant("옮김 A"), variant("옮김 B")];
    await generate(vs);
    await user.click(cards()[0]);
    await user.dblClick(cards()[1]);
    await waitFor(() => expect(navigate).toHaveBeenCalledTimes(1));
    expect(createMock).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ design: vs[1].design }), "ko");
  });

  it("만드는 중 더블클릭은 무시한다", async () => {
    createMock.mockReturnValueOnce(new Promise(() => {}));
    const vs = [variant("잠금 더블 A"), variant("잠금 더블 B")];
    await generate(vs);
    await user.click(cards()[0]);
    await user.click(editButton());
    await user.dblClick(cards()[1]);
    expect(createMock).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ design: vs[0].design }), "ko");
    expect(navigate).not.toHaveBeenCalled();
  });

  it("키보드만으로: Tab 으로 카드 → Enter 는 고르기만 → 버튼으로 옮겨 Enter = 편집", async () => {
    const vs = [variant("키 편집 A"), variant("키 편집 B")];
    await generate(vs);
    expect(cards()[0]).toHaveFocus();
    await user.tab();
    expect(cards()[1]).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(cards()[1]).toHaveAttribute("aria-pressed", "true");
    expect(createMock).not.toHaveBeenCalled();
    // 버튼은 결과 머리에 있어 카드보다 앞 순서다.
    await user.tab({ shift: true });
    await user.tab({ shift: true });
    expect(editButton()).toHaveFocus();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(navigate).toHaveBeenCalledWith("editor", "proj1"));
    expect(createMock).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ design: vs[1].design }), "ko");
  });
});

describe("T21.2(화면) 시안 생성 오른쪽 — 머리·주 버튼 하나·빈 상태·실패 상자", () => {
  const primaries = () => [...document.querySelectorAll("[class*='primary']")];

  it("머리 = `시안 비교` + 주 버튼 `이 시안으로 편집` 하나, 고른 안 글이 바뀐다", async () => {
    await generate([variant("머리 A"), variant("머리 B")]);
    expect(within(result()).getByRole("heading", { level: 2 })).toHaveTextContent(format("L_RESULT_TITLE"));
    expect(primaries()).toEqual([editButton()]);
    const hint = within(result()).getByTestId("pickHint");
    expect(hint).toHaveTextContent(format("I_RESULT_PICK"));
    await user.click(cards()[1]);
    expect(hint).toHaveTextContent(format("I_RESULT_PICKED", { letter: "B" }));
  });

  it("빈 상태: 제목·안내만, 주 버튼 없음", () => {
    render(<ResultEmpty />);
    const empty = screen.getByTestId("resultEmpty");
    expect(within(empty).getByRole("heading", { level: 2 })).toHaveTextContent(format("L_RESULT_TITLE"));
    expect(within(empty).getByRole("heading", { level: 3 })).toHaveTextContent(format("I_GEN_EMPTY_TITLE"));
    expect(empty).toHaveTextContent(format("I_GEN_EMPTY_HINT"));
    expect(within(empty).queryByRole("button")).toBeNull();
    expect(primaries()).toEqual([]);
  });

  it("실패 상자: 테두리 상자 안 제목·원인·유지 안내·버튼, 주 버튼 없음", () => {
    const state = { phase: "failed", error: { code: "E_LIMIT", message: "", params: { provider: "Claude" } }, provider: CLAUDE, retryOther: { id: "codex", name: "Codex" } } as const;
    render(<FailPanel state={state} onRetry={vi.fn()} onOpenSettings={vi.fn()} />);
    const box = screen.getByTestId("fail");
    expect(box).toHaveAttribute("role", "alert");
    expect(box.className).toMatch(/fail/);
    expect(within(box).getByRole("heading")).toHaveTextContent(format("L_GEN_FAIL_TITLE"));
    expect(box).toHaveTextContent(format("I_GEN_KEPT"));
    expect(within(box).getAllByRole("button").map((b) => b.textContent)).toEqual([format("L_GEN_RETRY"), format("L_GEN_RETRY_OTHER", { provider: "Codex" })]);
    expect(primaries()).toEqual([]);
  });
});
