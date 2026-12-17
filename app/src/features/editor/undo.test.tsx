import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, DesignChange, Preset, ProjectMeta } from "../../domain";
import { fonts, jobs, presets, projects, settings, type Opened } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { loadAiOverview } from "../settings";
import { EditorScreen, SaveStatus } from "./index";
import { MAX_WAIT_MS } from "./useAutosave";
import styles from "./Editor.module.css";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  projects: { open: vi.fn(), list: vi.fn(), reapply: vi.fn(), saveDesign: vi.fn(), history: vi.fn(), recordEdit: vi.fn(), undo: vi.fn() },
  presets: { list: vi.fn(), get: vi.fn() },
  templates: { save: vi.fn() },
  fonts: { list: vi.fn(), layout: vi.fn() },
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  settings: { get: vi.fn() },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ID = "aaaaaaaaaaaaaaaa";
const DESIGN = basic as Design;
const TITLE = DESIGN.elements[2];
const withTitle = (text: string): Design => ({ ...DESIGN, elements: DESIGN.elements.map((e) => (e === TITLE ? { ...e, text } : e)) });
const AFTER = withTitle("AI 세일");
const CHANGES: DesignChange[] = [{ id: TITLE.id, role: "title", kind: "text", from: "봄 시즌 세일", to: "AI 세일" }];
const PRESET = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, safeMargin: { top: 50, bottom: 50, left: 50, right: 50 } } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET, lastProvider: "claude" } as ProjectMeta;
const OPENED: Opened = { meta: META, design: DESIGN };
const CLAUDE = { id: "claude", name: "Claude" };
const OV = makeOverview({ order: ["claude"], ...subConns(subConn("claude")) });
const user = userEvent.setup();

const editMock = vi.mocked(jobs.edit);
const recordMock = vi.mocked(projects.recordEdit);
const undoMock = vi.mocked(projects.undo);
const historyMock = vi.mocked(projects.history);
const saveMock = vi.mocked(projects.saveDesign);

const renderEditor = () => render(<EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />);
const loaded = () => screen.findByRole("heading", { name: "가을 정기세일" });
const canvasText = (name: string) => within(screen.getByTestId("canvas")).queryByRole("button", { name });
const undoBtn = () => screen.getByRole("button", { name: "되돌리기" });
const reapplyBtn = () => screen.getByTestId("reapplyPreset");
const sendBtn = () => screen.getByRole("button", { name: "보내기" });
const exportBtn = () => screen.getByRole("button", { name: "출력" });
const emit = (ev: jobs.EditEvent) => act(() => editMock.mock.lastCall![1](ev));
const started = () => emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
const edited = (skipped = 0) => emit({ type: "edited", provider: CLAUDE, design: AFTER, changes: CHANGES, skipped });

/** 속성 패널에서 제목 문구를 바꾼다(직접 편집). from = 요소 목록의 지금 이름. */
async function editTitle(text: string, from = "봄 시즌 세일") {
  const layers = screen.getByRole("heading", { name: "요소" }).parentElement!;
  await user.click(within(layers).getByRole("button", { name: from }));
  await user.clear(screen.getByLabelText("텍스트"));
  await user.type(screen.getByLabelText("텍스트"), text);
  await user.tab();
}

async function send(message = "제목 바꿔 줘") {
  await user.type(screen.getByLabelText("수정 요청"), message);
  await waitFor(() => expect(sendBtn()).toBeEnabled());
  await user.click(sendBtn());
  await waitFor(() => expect(editMock).toHaveBeenCalled());
  await started();
}

beforeAll(async () => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  vi.mocked(settings.get).mockResolvedValue(OV);
  await loadAiOverview();
});

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(projects.open).mockResolvedValue(OPENED);
  vi.mocked(projects.list).mockResolvedValue([{ id: ID, meta: META }]);
  saveMock.mockResolvedValue(META);
  historyMock.mockResolvedValue({ chat: [], canUndo: false });
  recordMock.mockResolvedValue(META);
  undoMock.mockResolvedValue(DESIGN);
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
  vi.mocked(presets.list).mockResolvedValue([{ id: "p1", name: PRESET.name, w: 1080, h: 1920, orientation: "portrait" }]);
  vi.mocked(presets.get).mockResolvedValue(PRESET);
  vi.mocked(projects.reapply).mockResolvedValue(OPENED);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

describe("T7.2 되돌리기", () => {
  it("AI 결과 적용 → 직접 편집 → 확인창 → projects.undo → 직접 편집까지 복원·버튼 꺼짐", async () => {
    renderEditor();
    await loaded();
    expect(undoBtn()).toBeDisabled();
    await send();
    historyMock.mockResolvedValue({ chat: [{ at: "t", user: "제목 바꿔 줘", provider: CLAUDE, result: "ok", summary: "제목 문구 변경" }], canUndo: true });
    await edited();
    await waitFor(() => expect(canvasText("AI 세일")).toBeInTheDocument());
    expect(recordMock).toHaveBeenCalledExactlyOnceWith(ID, expect.objectContaining({ result: "ok", before: DESIGN, after: AFTER }));
    expect(await screen.findByText("Claude: 제목 문구 변경")).toBeInTheDocument();
    await waitFor(() => expect(undoBtn()).toBeEnabled());
    // 작업이 끝나면 포커스는 수정 요청 입력칸.
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();

    await editTitle("직접 고친 제목", "AI 세일");
    expect(canvasText("직접 고친 제목")).toBeInTheDocument();
    await user.click(undoBtn());
    const dlg = screen.getByTestId("undoDlg");
    expect(dlg).toHaveTextContent("AI 수정 직전으로 돌아갑니다. 그 뒤의 직접 편집도 함께 취소됩니다.");
    expect(undoMock).not.toHaveBeenCalled();
    await user.click(within(dlg).getByRole("button", { name: "되돌리기" }));
    await waitFor(() => expect(canvasText("봄 시즌 세일")).toBeInTheDocument());
    expect(undoMock).toHaveBeenCalledExactlyOnceWith(ID);
    expect(canvasText("직접 고친 제목")).not.toBeInTheDocument();
    expect(undoBtn()).toBeDisabled();
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();
    expect(screen.getByRole("status")).toHaveTextContent("AI 수정 직전으로 되돌렸습니다.");
    // 되돌린 뒤 대기 중이던 직접 편집 저장이 되돌린 시안을 덮지 않는다.
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    const at = undoMock.mock.invocationCallOrder[0];
    expect(saveMock.mock.invocationCallOrder.filter((o) => o > at)).toEqual([]);
  });

  it("다시 연 뒤에도 history 의 canUndo 로 되돌리기 가능, 기록 표시", async () => {
    historyMock.mockResolvedValue({ chat: [{ at: "t", user: "가격 빨갛게", provider: CLAUDE, result: "ok", summary: "가격 색 #E60012" }], canUndo: true });
    undoMock.mockResolvedValue(withTitle("수정 전"));
    renderEditor();
    await loaded();
    expect(historyMock).toHaveBeenCalledWith(ID);
    expect(await screen.findByText("가격 빨갛게")).toBeInTheDocument();
    await waitFor(() => expect(undoBtn()).toBeEnabled());
    await user.click(undoBtn());
    await user.click(within(screen.getByTestId("undoDlg")).getByRole("button", { name: "되돌리기" }));
    await waitFor(() => expect(canvasText("수정 전")).toBeInTheDocument());
    expect(undoBtn()).toBeDisabled();
  });

  it("되돌리기 실패는 확인창 버튼 근처에, 창·시안 그대로 · 취소하면 부르지 않는다", async () => {
    historyMock.mockResolvedValue({ chat: [], canUndo: true });
    undoMock.mockRejectedValue({ code: "E_FORMAT", message: "projects_undo E_FORMAT", params: { field: "undo", example: "-" } });
    renderEditor();
    await loaded();
    await waitFor(() => expect(undoBtn()).toBeEnabled());
    await user.click(undoBtn());
    await user.click(within(screen.getByTestId("undoDlg")).getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("undoDlg")).not.toBeInTheDocument();
    expect(undoMock).not.toHaveBeenCalled();
    await user.click(undoBtn());
    await user.click(within(screen.getByTestId("undoDlg")).getByRole("button", { name: "되돌리기" }));
    expect(await within(screen.getByTestId("undoDlg")).findByRole("alert")).toHaveTextContent("E_FORMAT");
    expect(canvasText("봄 시즌 세일")).toBeInTheDocument();
  });
});

describe("T7.5 수정 중 직접 편집 → 덮어쓰기 확인", () => {
  it("아니오 → 결과 버림·notApplied 기록·직접 편집 유지·되돌리기 그대로", async () => {
    renderEditor();
    await loaded();
    await send();
    await editTitle("직접 고친 제목");
    await edited();
    const dlg = await screen.findByTestId("overwriteDlg");
    expect(dlg).toHaveTextContent("편집 중 변경이 있습니다. AI 결과로 덮어쓸까요?");
    // 확인 대기 중에는 대화 칸의 취소 버튼이 없다.
    expect(within(screen.getByTestId("chatPane")).queryByRole("button", { name: "취소" })).not.toBeInTheDocument();
    await user.click(within(dlg).getByRole("button", { name: "아니오" }));
    expect(screen.queryByTestId("overwriteDlg")).not.toBeInTheDocument();
    await waitFor(() => expect(recordMock).toHaveBeenCalledExactlyOnceWith(ID, { user: "제목 바꿔 줘", provider: CLAUDE, result: "notApplied" }));
    expect(canvasText("직접 고친 제목")).toBeInTheDocument();
    expect(canvasText("AI 세일")).not.toBeInTheDocument();
    expect(undoBtn()).toBeDisabled();
  });

  it("예 → 직접 편집 포함 시안을 before 로 적용·되돌리기 켬", async () => {
    renderEditor();
    await loaded();
    await send();
    await editTitle("직접 고친 제목");
    await edited();
    // 백엔드는 ok 기록 뒤 canUndo true 를 돌려준다.
    historyMock.mockResolvedValue({ chat: [], canUndo: true });
    await user.click(within(await screen.findByTestId("overwriteDlg")).getByRole("button", { name: "예" }));
    await waitFor(() => expect(canvasText("AI 세일")).toBeInTheDocument());
    expect(recordMock).toHaveBeenCalledExactlyOnceWith(ID, expect.objectContaining({ result: "ok", before: withTitle("직접 고친 제목"), after: AFTER }));
    expect(undoBtn()).toBeEnabled();
  });
});

describe("T7.12 작업 중 비활성·이탈 취소·재적용 뒤 되돌리기 꺼짐", () => {
  it("작업 중 되돌리기·재적용·보내기·출력 비활성, 끝나면 다시 켬", async () => {
    historyMock.mockResolvedValue({ chat: [], canUndo: true });
    renderEditor();
    await loaded();
    await waitFor(() => expect(undoBtn()).toBeEnabled());
    await waitFor(() => expect(reapplyBtn()).toBeEnabled());
    expect(exportBtn()).toBeEnabled();
    await send();
    expect(undoBtn()).toBeDisabled();
    expect(reapplyBtn()).toBeDisabled();
    expect(screen.queryByRole("button", { name: "보내기" })).toBeNull();
    expect(exportBtn()).toBeDisabled();
    await emit({ type: "cancelled" });
    await waitFor(() => expect(reapplyBtn()).toBeEnabled());
    expect(undoBtn()).toBeEnabled();
    expect(exportBtn()).toBeEnabled();
  });

  it("편집기를 떠나면 진행 중 작업을 취소한다", async () => {
    const { unmount } = renderEditor();
    await loaded();
    await send();
    unmount();
    expect(jobs.cancel).toHaveBeenCalledWith("j1");
    await waitFor(() => expect(recordMock).toHaveBeenCalledWith(ID, expect.objectContaining({ result: "failed", code: "E_CANCELLED" })));
  });

  it("재적용 성공 뒤 되돌리기 꺼짐", async () => {
    historyMock.mockResolvedValue({ chat: [], canUndo: true });
    renderEditor();
    await loaded();
    await waitFor(() => expect(undoBtn()).toBeEnabled());
    await waitFor(() => expect(reapplyBtn()).toBeEnabled());
    await user.click(reapplyBtn());
    await user.click(screen.getByRole("button", { name: "적용" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("최신 프리셋 값을 적용했습니다."));
    expect(undoBtn()).toBeDisabled();
  });
});

describe("결과 적용과 자동 저장·안내", () => {
  it("결과 적용은 autosave.run 안 — 진행 중 저장을 기다리고 대기 변경은 결과를 덮지 않는다", async () => {
    let finish!: (m: ProjectMeta) => void;
    saveMock.mockImplementationOnce(() => new Promise((r) => (finish = r)));
    renderEditor();
    await loaded();
    await editTitle("첫 편집");
    await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));
    await editTitle("저장 대기 편집", "첫 편집");
    await send();
    await edited();
    // 진행 중 저장이 끝나기 전에는 기록하지 않는다.
    expect(recordMock).not.toHaveBeenCalled();
    await act(async () => finish(META));
    await waitFor(() => expect(canvasText("AI 세일")).toBeInTheDocument());
    expect(recordMock).toHaveBeenCalledTimes(1);
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    expect(saveMock).toHaveBeenCalledTimes(1);
  });

  it("결과 적용(recordEdit) 중 직접 편집은 막지 않고, 적용이 끝나면 버린다 — 옛 시안+편집본을 저장하지 않음", async () => {
    let finish!: (m: ProjectMeta) => void;
    recordMock.mockImplementationOnce(() => new Promise((r) => (finish = r)));
    renderEditor();
    await loaded();
    await send();
    await edited();
    await waitFor(() => expect(recordMock).toHaveBeenCalledTimes(1));
    await editTitle("적용 중 편집");
    expect(canvasText("적용 중 편집")).toBeInTheDocument();
    await act(async () => finish(META));
    await waitFor(() => expect(canvasText("AI 세일")).toBeInTheDocument());
    await new Promise((r) => setTimeout(r, MAX_WAIT_MS + 100));
    expect(saveMock).not.toHaveBeenCalled();
  });

  it("건너뛴 변경이 있으면 I_EDIT_PARTIAL, 훅이 보낸 기록 저장 실패는 오류 한 줄", async () => {
    renderEditor();
    await loaded();
    await send();
    await edited(1);
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("일부 변경을 적용하지 못했습니다"));
    recordMock.mockRejectedValueOnce({ code: "E_SAVE", message: "projects_record_edit E_SAVE", params: { path: "chat.json" } });
    await send("다시");
    await emit({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: { provider: "Claude", sec: "180" } }, retryOther: null });
    const alerts = await screen.findAllByRole("alert");
    expect(alerts.some((a) => a.textContent?.startsWith("E_SAVE:"))).toBe(true);
  });
});

describe("F9 상단 막대 출력 버튼", () => {
  const navigate = vi.fn();
  const renderWithNav = () => render(<EditorScreen title="편집" projectId={ID} navigate={navigate} />);

  it("상단 막대의 주 버튼은 출력 하나, 되돌리기·재적용·템플릿 저장은 보조 모양", async () => {
    renderWithNav();
    const bar = (await loaded()).parentElement!;
    expect([...bar.querySelectorAll(`.${styles.primary}`)]).toEqual(within(bar).getAllByRole("button", { name: "출력" }));
    for (const name of ["되돌리기", "최신 프리셋 다시 적용", "내 템플릿으로 저장"]) {
      expect(within(bar).getByRole("button", { name })).toHaveClass(styles.btn);
    }
  });

  it("진행 중 저장을 기다린 뒤 저장 대기 편집까지 저장하고 출력 화면으로 이동", async () => {
    let finish!: (m: ProjectMeta) => void;
    saveMock.mockImplementationOnce(() => new Promise((r) => (finish = r)));
    renderWithNav();
    await loaded();
    await editTitle("첫 편집");
    await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));
    await editTitle("저장 대기 편집", "첫 편집");
    await user.click(exportBtn());
    expect(navigate).not.toHaveBeenCalled();
    await act(async () => finish(META));
    await waitFor(() => expect(navigate).toHaveBeenCalledExactlyOnceWith("export"));
    expect(saveMock).toHaveBeenCalledTimes(2);
    expect(saveMock).toHaveBeenLastCalledWith(ID, withTitle("저장 대기 편집"));
    expect(saveMock.mock.invocationCallOrder[1]).toBeLessThan(navigate.mock.invocationCallOrder[0]);
  });

  it("바뀐 것이 없으면 saveDesign 을 부르지 않고 이동", async () => {
    renderWithNav();
    await loaded();
    await user.click(exportBtn());
    await waitFor(() => expect(navigate).toHaveBeenCalledExactlyOnceWith("export"));
    expect(saveMock).not.toHaveBeenCalled();
  });

  it("저장 실패면 이동하지 않고 상태줄에 오류·버튼 다시 켬(편집 화면 alert 없음), 그 시안은 대기로 남아 다시 누르면 같은 값을 저장", async () => {
    saveMock.mockRejectedValueOnce({ code: "E_SAVE", message: "projects_save_design E_SAVE", params: { path: "design.json" } });
    render(<SaveStatus />);
    renderWithNav();
    await loaded();
    await editTitle("고친 제목");
    await user.click(exportBtn());
    expect(await screen.findByText(/^E_SAVE: /)).toBeInTheDocument();
    await waitFor(() => expect(exportBtn()).toBeEnabled());
    expect(navigate).not.toHaveBeenCalled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.click(exportBtn());
    await waitFor(() => expect(navigate).toHaveBeenCalledExactlyOnceWith("export"));
    expect(saveMock).toHaveBeenCalledTimes(2);
    expect(saveMock).toHaveBeenLastCalledWith(ID, withTitle("고친 제목"));
  });

  it("이동 처리 중에는 버튼이 꺼져 두 번 눌러도 저장·이동은 한 번", async () => {
    let finish!: (m: ProjectMeta) => void;
    saveMock.mockImplementationOnce(() => new Promise((r) => (finish = r)));
    renderWithNav();
    await loaded();
    await editTitle("고친 제목");
    await user.dblClick(exportBtn());
    expect(exportBtn()).toBeDisabled();
    await act(async () => finish(META));
    await waitFor(() => expect(navigate).toHaveBeenCalledOnce());
    expect(saveMock).toHaveBeenCalledOnce();
  });

  it("저장이 끝나기 전에 편집기를 떠나면, 저장이 성공해도 이동하지 않는다", async () => {
    let finish!: (m: ProjectMeta) => void;
    saveMock.mockImplementationOnce(() => new Promise((r) => (finish = r)));
    const { unmount } = renderWithNav();
    await loaded();
    await editTitle("고친 제목");
    await user.click(exportBtn());
    await waitFor(() => expect(saveMock).toHaveBeenCalledOnce());
    unmount();
    await act(async () => finish(META));
    await new Promise((r) => setTimeout(r, 50));
    expect(navigate).not.toHaveBeenCalled();
  });
});
