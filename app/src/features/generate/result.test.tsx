import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { AppError, assets, fonts, jobs, log, presets, projects, templates, type JobEvent, type ProviderRef, type Variant } from "../../ipc";
import { setLanguage } from "../../ui/messages";
import { GenerateScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn() },
  templates: { list: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  assets: { import: vi.fn(), clearTmp: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
  projects: { create: vi.fn() },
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

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(presets.list).mockResolvedValue(SUMMARY);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  // "漢" 이 든 글자만 대체 폰트로 그렸다고 답한다.
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map((t) => ({ lines: [], contentHeight: 0, fallback: t.content.includes("漢") })));
  vi.mocked(assets.import).mockImplementation(async (f) => ({ key: PHOTO, name: f.name, mime: "image/png", w: 800, h: 600 }));
  vi.mocked(assets.clearTmp).mockResolvedValue(null);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  createMock.mockResolvedValue({ id: "proj1" } as ProjectMeta);
});

const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const cards = () => screen.queryAllByTestId("variant");
const result = () => screen.getByTestId("result");

/** 사진 1장 첨부 → 프롬프트 → 시안 만들기 → started → done. */
async function generate(designs: Variant[], requested = designs.length) {
  render(<GenerateScreen title="시안 생성" navigate={navigate} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await user.upload(screen.getByTestId("fileInput"), new File(["x"], "coat_model.jpg"));
  await waitFor(() => expect(screen.getByRole("button", { name: "파일 추가" })).toBeEnabled());
  await user.type(screen.getByLabelText("프롬프트"), "봄 시즌 세일 30% 세로형");
  await user.click(screen.getByRole("button", { name: "시안 만들기" }));
  await waitFor(() => expect(generateMock).toHaveBeenCalled());
  emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
  emit({ type: "done", requested, provider: CLAUDE, preset: PRESET, designs });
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

describe("카드 선택 → 프로젝트 생성 → 편집기", () => {
  it("고른 시안·첨부 정보·프롬프트·프리셋으로 create 한 번, 만든 뒤 editor 로", async () => {
    const vs = [variant("선택 A"), variant("선택 B", { templateId: "builtin-new-portrait", templateName: "신상품 세로" })];
    await generate(vs);
    await user.click(cards()[1]);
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

  it("T14.10(화면) 고르는 시점의 화면 언어를 create 에 넘긴다", async () => {
    await generate([variant("언어 A")]);
    act(() => setLanguage("en"));
    await user.click(cards()[0]);
    expect(createMock.mock.lastCall?.[1]).toBe("en");
  });

  it("만드는 중에는 모든 카드를 잠그고 다시 눌러도 한 번만 보낸다", async () => {
    createMock.mockReturnValueOnce(new Promise(() => {}));
    await generate([variant("잠금 A"), variant("잠금 B")]);
    await user.click(cards()[0]);
    for (const c of cards()) expect(c).toBeDisabled();
    await user.click(cards()[1]);
    expect(createMock).toHaveBeenCalledTimes(1);
    expect(result()).toHaveTextContent("프로젝트를 만들고 있습니다.");
    expect(navigate).not.toHaveBeenCalled();
  });

  it("실패하면 결과 묶음에 원인을 보이고 다시 고를 수 있다, AppError 가 아닌 값만 E_IPC 로그", async () => {
    createMock.mockRejectedValueOnce(new AppError("E_SAVE", "projects_create E_SAVE", { path: "projects" }));
    await generate([variant("실패 A"), variant("실패 B")]);
    await user.click(cards()[0]);
    const alert = await within(result()).findByTestId("createError");
    expect(alert).toHaveAttribute("role", "alert");
    expect(alert).toHaveTextContent("프로젝트를 만들지 못했습니다.");
    expect(alert).toHaveTextContent("E_SAVE: 저장하지 못했습니다: projects");
    expect(log.error).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
    for (const c of cards()) expect(c).toBeEnabled();
    createMock.mockRejectedValueOnce("boom");
    await user.click(cards()[1]);
    await waitFor(() => expect(within(result()).getByTestId("createError")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (projects_create)"));
    expect(log.error).toHaveBeenCalledWith("generate projects_create E_IPC");
    expect(createMock).toHaveBeenCalledTimes(2);
  });
});
