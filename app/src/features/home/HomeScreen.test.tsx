import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import noted from "../../../shared/fixtures/design/v1/image-note.json";
import en from "../../../shared/messages.en.json";
import type { Language } from "../../ui/messages";
import { AppError, fonts, log, projects, type AiOverview, type ListItem, type Opened } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import type { Design, Preset, ProjectMeta } from "../../domain";
import { HomeScreen } from "./index";

// AI 개요 저장소는 모듈 단위라 띠 시험은 resetModules 로 새로 불러온다. 그 뒤에도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({
  projects: { list: vi.fn(), open: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
  settings: { get: vi.fn(), setDefault: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
}));

const listMock = vi.mocked(projects.list);
const openMock = vi.mocked(projects.open);

function renderHome() {
  const navigate = vi.fn();
  render(<HomeScreen title="홈" navigate={navigate} />);
  return navigate;
}

const meta = (id: string, name: string, updatedAt: string): ProjectMeta =>
  ({ v: 1, id, name, updatedAt, createdAt: updatedAt, preset: { name: `${name} 프리셋` } as Preset }) as ProjectMeta;
const item = (n: number): ListItem => {
  const id = String(n).repeat(16);
  return { id, meta: meta(id, `프로젝트 ${n}`, `2026-12-0${9 - n}T10:0${n}:00+09:00`) };
};
const broken = (n: number): ListItem => ({ id: String(n).repeat(16), meta: null });

beforeEach(() => {
  listMock.mockReset().mockResolvedValue([]);
  openMock.mockReset();
  vi.mocked(log.error).mockClear();
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockReset().mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

describe("HomeScreen", () => {
  it("새 시안 만들기 → 시안 생성", async () => {
    const navigate = renderHome();
    await userEvent.click(screen.getByRole("button", { name: "새 시안 만들기" }));
    expect(navigate.mock.calls).toEqual([["generate"]]);
  });

  it("작업 흐름은 프리셋 고르기·시안 생성·편집·출력 순서이고 누르면 그 화면", async () => {
    const navigate = renderHome();
    const steps = within(screen.getByRole("list")).getAllByRole("button");
    ["프리셋 고르기", "시안 생성", "편집", "출력"].forEach((name, i) => expect(steps[i]).toHaveAccessibleName(new RegExp(`^${name} `)));
    for (const step of steps) await userEvent.click(step);
    expect(navigate.mock.calls).toEqual([["presets"], ["generate"], ["editor"], ["export"]]);
  });

  it("모든 프로젝트 보기 → 프로젝트", async () => {
    const navigate = renderHome();
    await userEvent.click(screen.getByRole("button", { name: "모든 프로젝트 보기" }));
    expect(navigate.mock.calls).toEqual([["projects"]]);
  });

  it("목록 읽기 실패 → 문구와 다시 불러오기", async () => {
    listMock.mockReset().mockRejectedValueOnce({ code: "E_FILE_READ", message: "", params: {} }).mockResolvedValueOnce([item(1)]);
    renderHome();
    expect(await screen.findByRole("alert")).toHaveTextContent("프로젝트 목록을 불러오지 못했습니다.");
    await userEvent.click(screen.getByRole("button", { name: "다시 불러오기" }));
    expect(await screen.findByTestId(`recent-${item(1).id}`)).toBeInTheDocument();
  });
});

describe("T10.7 홈 최근 프로젝트", () => {
  it("손상을 뺀 앞 3개를 백엔드 순서대로 이름·프리셋 이름·수정 시각과 함께 보인다", async () => {
    listMock.mockResolvedValue([item(1), broken(7), item(2), item(3), item(4), broken(8)]);
    renderHome();
    const cards = within(await screen.findByTestId("recent")).getAllByRole("button");
    expect(cards.map((c) => c.dataset.testid)).toEqual([1, 2, 3].map((n) => `recent-${item(n).id}`));
    expect(cards[0]).toHaveTextContent("프로젝트 1");
    expect(cards[0]).toHaveTextContent("프로젝트 1 프리셋");
    expect(cards[0]).toHaveTextContent("2026. 12. 8. 오전 10:01 수정");
    expect(screen.queryByText("열 수 없음")).not.toBeInTheDocument();
    // 썸네일만 보이는 3개를 차례로 연다. 손상은 열지 않는다.
    await waitFor(() => expect(openMock.mock.calls).toEqual([1, 2, 3].map((n) => [item(n).id])));
  });

  it("보일 프로젝트가 0개(손상만)면 안내 한 줄", async () => {
    listMock.mockResolvedValue([broken(7)]);
    renderHome();
    expect(await screen.findByText("새 시안을 만들면 여기에 표시됩니다.")).toBeInTheDocument();
    expect(screen.queryByTestId("recent")).not.toBeInTheDocument();
  });

  it("T21.2 0개면 빈 상자에 제목 줄과 안내 줄 두 줄", async () => {
    renderHome();
    const hint = await screen.findByText("새 시안을 만들면 여기에 표시됩니다.");
    const box = hint.parentElement!;
    expect(box).toHaveAttribute("data-testid", "recent-empty");
    expect([...box.children].map((el) => el.textContent).filter(Boolean)).toEqual(["아직 프로젝트가 없습니다.", "새 시안을 만들면 여기에 표시됩니다."]);
  });

  it("누르면 열어 확인한 뒤 편집 화면으로", async () => {
    listMock.mockResolvedValue([item(1)]);
    openMock.mockResolvedValue({ meta: item(1).meta } as Opened);
    const navigate = renderHome();
    await userEvent.click(await screen.findByTestId(`recent-${item(1).id}`));
    expect(openMock).toHaveBeenCalledWith(item(1).id);
    await waitFor(() => expect(navigate.mock.calls).toEqual([["editor", item(1).id]]));
  });

  it("여는 중에 다른 화면으로 가면(언마운트) 늦은 응답으로 편집 화면에 가지 않는다", async () => {
    listMock.mockResolvedValue([item(1)]);
    let resolve!: (v: Opened) => void;
    openMock.mockReturnValue(new Promise<Opened>((r) => (resolve = r)));
    const navigate = vi.fn();
    const { unmount } = render(<HomeScreen title="홈" navigate={navigate} />);
    await userEvent.click(await screen.findByTestId(`recent-${item(1).id}`));
    unmount();
    resolve({ meta: item(1).meta } as Opened);
    await new Promise((r) => setTimeout(r, 0));
    expect(navigate).not.toHaveBeenCalled();
  });

  it("열다가 손상(E_FILE_BROKEN)이면 홈에 머물고 프로젝트 이름이 든 E_FILE_BROKEN", async () => {
    listMock.mockResolvedValue([item(1)]);
    openMock.mockRejectedValue({ code: "E_FILE_BROKEN", message: "", params: { file: "project.json" } });
    const navigate = renderHome();
    await userEvent.click(await screen.findByTestId(`recent-${item(1).id}`));
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_BROKEN: 프로젝트 1: 파일을 읽을 수 없습니다");
    expect(navigate).not.toHaveBeenCalled();
    expect(screen.getByTestId(`recent-${item(1).id}`)).toBeEnabled();
  });

  it("열다가 없음(null)이어도 홈에 머물고 E_FILE_BROKEN", async () => {
    listMock.mockResolvedValue([item(2)]);
    openMock.mockResolvedValue(null);
    const navigate = renderHome();
    await userEvent.click(await screen.findByTestId(`recent-${item(2).id}`));
    expect(await screen.findByRole("alert")).toHaveTextContent("E_FILE_BROKEN: 프로젝트 2: 파일을 읽을 수 없습니다");
    expect(navigate).not.toHaveBeenCalled();
  });
});

describe("T10.8 홈 최근 썸네일", () => {
  const thumb = async (n: number) => within(await screen.findByTestId(`recent-${item(n).id}`)).getByTestId("thumb");

  it("최근 카드가 projects.open 결과를 DesignView 로 그리고, 카드 이름은 그대로", async () => {
    listMock.mockResolvedValue([item(1)]);
    openMock.mockResolvedValue({ meta: item(1).meta, design: noted as Design } as Opened);
    renderHome();
    const art = await within(await thumb(1)).findByRole("img", { hidden: true, name: "프로젝트 1" });
    expect(art).toHaveAttribute("viewBox", "0 0 1080 1920");
    expect(openMock).toHaveBeenCalledExactlyOnceWith(item(1).id);
    expect(screen.getByTestId(`recent-${item(1).id}`)).toHaveAccessibleName(/^프로젝트 1/);
  });

  it.each([
    ["열기 실패(손상)", () => openMock.mockRejectedValue(new AppError("E_FILE_BROKEN", "projects_open E_FILE_BROKEN"))],
    ["사라진 프로젝트(null)", () => openMock.mockResolvedValue(null)],
  ])("%s → 썸네일 없이 회색 자리, 홈 오류·화면 로그 없음, 누를 수 있음", async (_, arrange) => {
    arrange();
    listMock.mockResolvedValue([item(1)]);
    renderHome();
    await waitFor(() => expect(openMock).toHaveBeenCalledOnce());
    await (openMock.mock.results[0].value as Promise<unknown>).catch(() => null);
    expect(await thumb(1)).toBeEmptyDOMElement();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByTestId(`recent-${item(1).id}`)).toBeEnabled();
    expect(log.error).not.toHaveBeenCalled();
  });

  it("화면을 떠난 뒤 온 응답은 그리지 않고 남은 카드는 열지 않는다", async () => {
    let answer: (v: Opened) => void = () => {};
    openMock.mockImplementationOnce(() => new Promise((ok) => (answer = ok)));
    listMock.mockResolvedValue([item(1), item(2)]);
    const { unmount } = render(<HomeScreen title="홈" navigate={vi.fn()} />);
    await thumb(2);
    await waitFor(() => expect(openMock).toHaveBeenCalledExactlyOnceWith(item(1).id));
    unmount();
    answer({ meta: item(1).meta, design: noted as Design } as Opened);
    await new Promise((r) => setTimeout(r, 0));
    expect(openMock).toHaveBeenCalledOnce();
    expect(fonts.layout).not.toHaveBeenCalled();
  });
});

describe("T26 홈 기본 AI 안내 띠", () => {
  const CONN = subConns(subConn("claude"), subConn("codex"));
  const notice = () => screen.queryByTestId("notice");

  /** 개요를 불러온 새 저장소로 홈을 그린다. withDialog 면 설정 창(AI 절)도 함께. lang 은 새로 불러온 카탈로그 모듈에 건다. */
  async function renderBand(ov: AiOverview, withDialog = false, lang: Language = "ko") {
    m.settings.get.mockResolvedValue(ov);
    vi.resetModules();
    (await import("../../ui/messages")).setLanguage(lang);
    const { loadAiOverview, SettingsWindow } = await import("../settings");
    const home = await import("./index");
    await loadAiOverview();
    const navigate = vi.fn();
    render(
      <>
        <home.HomeScreen title="홈" navigate={navigate} />
        {withDialog && <SettingsWindow open onClose={vi.fn()} onUpdateFound={vi.fn()} />}
      </>,
    );
    return navigate;
  }

  it.each([
    ["연결 0개", makeOverview(subConns())],
    ["기본 AI 있음", makeOverview({ ...CONN, default: "claude" })],
  ])("T26.1 %s → 띠 없음", async (_, ov) => {
    await renderBand(ov);
    await screen.findByRole("heading", { level: 1, name: "홈" });
    expect(notice()).not.toBeInTheDocument();
  });

  it("T26.1 연결은 있고 기본 AI 가 없으면 맨 위 띠(status), 기본 AI 를 고르면 바로 사라진다", async () => {
    await renderBand(makeOverview(CONN), true);
    const band = notice()!;
    expect(band).toHaveAttribute("role", "status");
    expect(band).toHaveTextContent("설정에서 기본 AI 를 고르세요설정 열기");
    expect(band.parentElement!.firstElementChild).toBe(band);
    m.settings.setDefault.mockResolvedValueOnce(makeOverview({ ...CONN, default: "codex" }));
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "기본 AI" }), "codex");
    expect(m.settings.setDefault).toHaveBeenCalledExactlyOnceWith("codex");
    await waitFor(() => expect(notice()).not.toBeInTheDocument());
  });

  it("T26.2 설정 열기 → 설정(AI 절이 기본)", async () => {
    const navigate = await renderBand(makeOverview(CONN));
    await userEvent.click(within(notice()!).getByRole("button", { name: "설정 열기" }));
    expect(navigate.mock.calls).toEqual([["settings"]]);
  });

  it("T26.4 영어면 띠 문구·단추가 en 카탈로그 값", async () => {
    await renderBand(makeOverview(CONN), false, "en");
    const { format } = await import("../../ui/messages");
    const band = notice()!;
    expect(band).toHaveTextContent(format("I_AI_PICK_DEFAULT"));
    expect(within(band).getByRole("button", { name: format("L_GEN_OPEN_SETTINGS") })).toBeInTheDocument();
    expect(format("L_GEN_OPEN_SETTINGS")).toBe(en.L_GEN_OPEN_SETTINGS);
    expect(format("I_AI_PICK_DEFAULT")).toBe(en.I_AI_PICK_DEFAULT);
  });

  it("T26.4 Tab 으로 설정 열기에 닿아 Enter → 설정 1회", async () => {
    const navigate = await renderBand(makeOverview(CONN));
    await userEvent.tab();
    expect(within(notice()!).getByRole("button", { name: "설정 열기" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(navigate.mock.calls).toEqual([["settings"]]);
  });
});
