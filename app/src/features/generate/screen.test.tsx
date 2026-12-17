import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design } from "../../domain";
import { AppError, fonts, jobs, log, presets, settings, templates, type TemplateItem } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { loadAiOverview } from "../settings";
import { GenerateScreen } from "./index";
import { useFontDeps } from "../../canvas";
import { fontSource } from "./GenerateScreen";

const useLayoutDeps = () => useFontDeps(fontSource);

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  presets: { list: vi.fn() },
  templates: { list: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
  settings: { get: vi.fn() },
}));

// 만들기는 기본 AI 가 있어야 켜진다(F22).
beforeAll(async () => {
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
});

const PRESETS: presets.PresetSummary[] = [
  { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" },
  { id: "p2", name: "에스컬레이터 가로", w: 1920, h: 1080, orientation: "landscape" },
];
const PORTRAIT = basic as Design;
const LANDSCAPE: Design = { ...PORTRAIT, canvas: { ...PORTRAIT.canvas, w: 1920, h: 1080 } };
const tpl = (id: string, name: string, o: "portrait" | "landscape"): TemplateItem => ({
  id,
  name,
  orientation: o,
  builtin: true,
  design: o === "portrait" ? PORTRAIT : LANDSCAPE,
});
const TEMPLATES = [tpl("builtin-sale-portrait", "세일 세로", "portrait"), tpl("builtin-new-landscape", "신상품 가로", "landscape")];
const FONTS: fonts.FontFamily[] = [
  { family: "Pretendard", weights: [400, 700], source: "builtin", files: [{ weight: 400, asset: "builtin-fonts/Pretendard-Regular.otf" }, { weight: 700, asset: "builtin-fonts/Pretendard-Bold.otf" }] },
  { family: "Noto Sans KR", weights: [400], source: "builtin", files: [{ weight: 400, asset: "builtin-fonts/NotoSansKR-Regular.otf" }] },
  { family: "브랜드체", weights: [400], source: "upload", files: [{ weight: 400, asset: `fonts/${"a".repeat(64)}.ttf` }] },
];
const DIFF = " (프리셋과 방향 다름)";

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(presets.list).mockResolvedValue(PRESETS);
  vi.mocked(templates.list).mockResolvedValue(TEMPLATES);
  vi.mocked(fonts.list).mockResolvedValue(FONTS);
  // 레이아웃은 오지 않는 채로 둔다(썸네일은 도형·자리 표시만).
  vi.mocked(fonts.layout).mockReturnValue(new Promise(() => {}));
});

/** 화면을 띄우고 프리셋·갤러리가 들어올 때까지 기다린다. */
async function renderScreen() {
  render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await screen.findByTestId("tpls");
}
const headings = () => within(screen.getByTestId("tpls")).getAllByRole("heading", { level: 3 }).map((h) => h.textContent);

describe("T21.7 시안 생성 AI 패널", () => {
  const fold = () => screen.getByRole("button", { name: /^AI 패널 (접기|펼치기)$/ });
  const content = () => document.getElementById(fold().getAttribute("aria-controls") ?? "")!;
  const before = (a: Element, b: Element) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

  it("머리 = 제목·접기, 접으면 내용을 숨기고 입력 글은 남는다", async () => {
    await renderScreen();
    expect(screen.getByRole("region", { name: "시안 생성" })).toContainElement(fold());
    expect(screen.getByRole("heading", { level: 2, name: "시안 생성" })).toBeVisible();
    await userEvent.type(screen.getByLabelText("프롬프트"), "봄 세일");
    await userEvent.click(fold());
    expect(fold()).toHaveAttribute("aria-expanded", "false");
    expect(fold()).toHaveAccessibleName("AI 패널 펼치기");
    expect(screen.getByLabelText("프롬프트")).not.toBeVisible();
    await userEvent.click(fold());
    expect(fold()).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByLabelText("프롬프트")).toHaveValue("봄 세일");
  });

  it("본문(소개·제안)만 스크롤 칸이고 옵션 줄·입력 카드·연결 줄은 그 뒤 맨 아래 칸", async () => {
    await renderScreen();
    const [body, footer] = [...content().children] as HTMLElement[];
    expect(content().children).toHaveLength(2);
    expect(within(body).getByRole("heading", { level: 3, name: "AI로 시안 만들기" })).toBeInTheDocument();
    expect(within(body).getAllByRole("button").map((b) => b.textContent)).toEqual([
      "크리스마스 할인 포스터, 세로형",
      "봄 신상품 입고 안내 포스터",
      "주말 한정 특가, 가격을 크게",
    ]);
    expect(body).not.toContainElement(screen.getByLabelText("프롬프트"));
    expect(before(body, footer)).toBe(true);
    const order = [
      screen.getByLabelText("프리셋"),
      screen.getByRole("group", { name: "시안 수" }),
      screen.getByTestId("attachments"),
      screen.getByLabelText("프롬프트"),
      screen.getByRole("button", { name: "시안 만들기" }),
      screen.getByRole("button", { name: /^연결:/ }),
    ];
    order.forEach((el) => expect(footer).toContainElement(el));
    order.slice(1).forEach((el, i) => expect(before(order[i], el)).toBe(true));
    expect(within(screen.getByTestId("opts")).queryByLabelText("프롬프트")).toBeNull();
  });

  it("제안을 누르면 입력칸만 채우고 보내지 않는다", async () => {
    await renderScreen();
    await userEvent.click(screen.getByRole("button", { name: "봄 신상품 입고 안내 포스터" }));
    expect(screen.getByLabelText("프롬프트")).toHaveValue("봄 신상품 입고 안내 포스터");
    expect(screen.getByLabelText("프롬프트")).toHaveFocus();
    expect(jobs.generate).not.toHaveBeenCalled();
  });
});

describe("생성 화면 템플릿 갤러리", () => {
  it("오른쪽에 갤러리와 썸네일을 보이고 자동 선택이 기본이다(T4.1)", async () => {
    await renderScreen();
    expect(headings()).toEqual(["기본 템플릿, 세로", `기본 템플릿, 가로${DIFF}`, "내 템플릿"]);
    expect(within(screen.getByTestId("tpls")).getAllByRole("img")).toHaveLength(2);
    expect(screen.getByTestId("autoT")).toBeChecked();
    expect(screen.getByText("시안을 만들 준비가 되었습니다.")).toHaveAttribute("role", "status");
    expect(fonts.layout).toHaveBeenCalled();
  });

  it("프리셋을 바꾸면 방향 다름 표시가 바뀐다(T4.4)", async () => {
    await renderScreen();
    await userEvent.selectOptions(screen.getByLabelText("프리셋"), "p2");
    expect(headings()).toEqual([`기본 템플릿, 세로${DIFF}`, "기본 템플릿, 가로", "내 템플릿"]);
  });

  it("고른 템플릿이 만들기 요청에 들어가고, 자동이면 null", async () => {
    vi.mocked(jobs.generate).mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
    vi.mocked(jobs.cancel).mockResolvedValue(null);
    await renderScreen();
    await userEvent.type(screen.getByLabelText("프롬프트"), "봄 세일");
    const go = screen.getByRole("button", { name: "시안 만들기" });
    const sent = () => vi.mocked(jobs.generate).mock.lastCall!;
    await userEvent.click(go);
    expect(sent()[0]).toEqual({ presetId: "p1", prompt: "봄 세일", count: 3, attachments: [], templateId: null, provider: "claude", choice: { provider: "claude", model: null, effort: null } });
    act(() => sent()[1]({ type: "cancelled" }));
    await userEvent.click(screen.getByRole("button", { name: "신상품 가로" }));
    expect(screen.getByTestId("autoT")).not.toBeChecked();
    await userEvent.click(go);
    expect(sent()[0]).toMatchObject({ templateId: "builtin-new-landscape", provider: "claude" });
  });

  it("템플릿 목록을 못 읽으면 안내하고 폼은 그대로 쓴다", async () => {
    vi.mocked(templates.list).mockRejectedValue(new AppError("E_DATA_DIR", "templates_list E_DATA_DIR", { path: "/data" }));
    render(<GenerateScreen title="시안 생성" navigate={vi.fn()} />);
    const fail = await screen.findByTestId("tplError");
    expect(fail).toHaveAttribute("role", "alert");
    expect(fail).toHaveTextContent("템플릿 목록을 불러오지 못했습니다.");
    expect(fail).toHaveTextContent("E_DATA_DIR: /data를 만들 수 없습니다");
    expect(screen.queryByTestId("tpls")).toBeNull();
    expect(log.error).not.toHaveBeenCalled();
    await userEvent.type(screen.getByLabelText("프롬프트"), "봄 세일");
    expect(screen.getByRole("button", { name: "시안 만들기" })).toBeEnabled();
  });
});

describe("useLayoutDeps", () => {
  it("폰트 목록을 받기 전엔 null, 받으면 fonts.layout·내장(대체 폰트 포함)·업로드 주소를 쓴다", async () => {
    const { result } = renderHook(() => useLayoutDeps());
    expect(result.current).toBeNull();
    await waitFor(() => expect(result.current).not.toBeNull());
    const deps = result.current!;
    expect(deps.fetch).toBe(fonts.layout);
    expect(deps.fontUrlOf({ family: "Pretendard", weight: 700 })).toBe("popasset://localhost/builtin-fonts/Pretendard-Bold.otf");
    expect(deps.fontUrlOf({ family: "Noto Sans KR", weight: 400 })).toBe("popasset://localhost/builtin-fonts/NotoSansKR-Regular.otf");
    expect(deps.fontUrlOf({ family: "브랜드체", weight: 400 })).toBe(`popasset://localhost/fonts/${"a".repeat(64)}.ttf`);
    expect(() => deps.fontUrlOf({ family: "Pretendard", weight: 500 })).toThrow();
    expect(() => deps.fontUrlOf({ family: "없는 글꼴", weight: 400 })).toThrow();
  });

  it("fontVersion 은 같은 목록이면 같고 목록이 바뀌면 바뀐다", async () => {
    const versionWith = async (list: fonts.FontFamily[]) => {
      vi.mocked(fonts.list).mockResolvedValue(list);
      const { result, unmount } = renderHook(() => useLayoutDeps());
      await waitFor(() => expect(result.current).not.toBeNull());
      unmount();
      return result.current!.fontVersion;
    };
    const first = await versionWith(FONTS);
    expect(await versionWith(FONTS)).toBe(first);
    expect(await versionWith(FONTS.slice(0, 2))).not.toBe(first);
  });

  it("폰트 목록을 못 읽으면 fetch 가 그 오류로 거부한다", async () => {
    const err = new AppError("E_DATA_DIR", "fonts_list E_DATA_DIR", { path: "/data" });
    vi.mocked(fonts.list).mockRejectedValue(err);
    const { result } = renderHook(() => useLayoutDeps());
    await waitFor(() => expect(result.current).not.toBeNull());
    await expect(result.current!.fetch([])).rejects.toBe(err);
    expect(log.error).not.toHaveBeenCalled();
  });
});
