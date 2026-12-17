import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import basic from "../../../shared/fixtures/design/v1/basic.json";
import type { Design, DesignChange, Preset, ProjectMeta } from "../../domain";
import { fonts, jobs, presets, projects, settings, type Opened } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { format, setLanguage } from "../../ui/messages";
import { StatusSlots, useStatusTarget } from "../../ui/statusSlot";
import { loadAiOverview } from "../settings";
import { EditorScreen } from "./index";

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
const SHAPE = DESIGN.elements.find((e) => e.kind === "shape")!;
const ADDED: Design = { ...DESIGN, elements: [...DESIGN.elements, { ...SHAPE, id: "add00001" }] };
const ADD: DesignChange[] = [{ id: "add00001", role: null, kind: "add" }];
const GONE = ADDED.elements.filter((e) => e.kind === "shape").map((e) => e.id).slice(0, 2);
const REMOVED: Design = { ...ADDED, elements: ADDED.elements.filter((e) => !GONE.includes(e.id)) };
const REMOVE: DesignChange[] = GONE.map((id) => ({ id, role: null, kind: "remove" }));
const PRESET = { id: "p1", name: "세로", w: 1080, h: 1920, safeMargin: { top: 50, bottom: 50, left: 50, right: 50 } } as Preset;
const META = { v: 1, id: ID, name: "가을 정기세일", presetSourceId: "p1", preset: PRESET, lastProvider: "claude" } as ProjectMeta;
const OPENED: Opened = { meta: META, design: DESIGN };
const CLAUDE = { id: "claude", name: "Claude" };
const user = userEvent.setup();

const editMock = vi.mocked(jobs.edit);
const historyMock = vi.mocked(projects.history);

/** shell 상태줄 대신: 왼쪽 자리만 있는 막대. */
function Bar() {
  return <footer data-testid="status" ref={useStatusTarget("left")} />;
}

const editor = () => <EditorScreen title="편집" projectId={ID} navigate={vi.fn()} />;
const frame = (children: ReactNode) => (
  <StatusSlots>
    {children}
    <Bar />
  </StatusSlots>
);
const status = () => screen.getByTestId("status");
const count = (n: number) => format("L_EDITOR_ELEMENTS", { n });

/** AI 수정 한 번: 보냄 → 시작 → 결과 도착 → 적용(되돌리기 켜짐)까지. */
async function aiEdit(design: Design, changes: DesignChange[]) {
  const calls = editMock.mock.calls.length;
  await user.type(screen.getByLabelText("수정 요청"), "바꿔 줘");
  await waitFor(() => expect(screen.getByRole("button", { name: "보내기" })).toBeEnabled());
  await user.click(screen.getByRole("button", { name: "보내기" }));
  await waitFor(() => expect(editMock).toHaveBeenCalledTimes(calls + 1));
  const emit = (ev: jobs.EditEvent) => act(() => editMock.mock.lastCall![1](ev));
  await emit({ type: "started", jobId: `j${calls}`, provider: CLAUDE, stepped: false });
  historyMock.mockResolvedValue({ chat: [], canUndo: true });
  await emit({ type: "edited", provider: CLAUDE, design, changes, skipped: 0 });
  await waitFor(() => expect(screen.getByRole("button", { name: "되돌리기" })).toBeEnabled());
}

beforeAll(async () => {
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ order: ["claude"], ...subConns(subConn("claude")) }));
  await loadAiOverview();
});

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(projects.open).mockResolvedValue(OPENED);
  vi.mocked(projects.list).mockResolvedValue([{ id: ID, meta: META }]);
  vi.mocked(projects.saveDesign).mockResolvedValue(META);
  historyMock.mockResolvedValue({ chat: [], canUndo: false });
  vi.mocked(projects.recordEdit).mockResolvedValue(META);
  vi.mocked(projects.undo).mockResolvedValue(ADDED);
  editMock.mockResolvedValue({ jobId: "j", unsubscribe: vi.fn() });
  vi.mocked(jobs.cancel).mockResolvedValue(null);
  vi.mocked(presets.list).mockResolvedValue([{ id: "p1", name: PRESET.name, w: 1080, h: 1920, orientation: "portrait" }]);
  vi.mocked(presets.get).mockResolvedValue(PRESET);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(fonts.layout).mockImplementation(async (texts) => texts.map(() => ({ lines: [], contentHeight: 0, fallback: false })));
});

afterEach(() => act(() => setLanguage("ko")));

describe("편집기 상태줄 요소 수 (T23.5)", () => {
  it("AI 적용으로 요소가 더해지고 빠질 때와 되돌린 뒤 n 이 시안 요소 수와 같다", async () => {
    render(frame(editor()));
    await screen.findByRole("heading", { name: META.name });
    expect(status().textContent).toBe(count(DESIGN.elements.length));
    expect(status().textContent).toBe("요소 8개");

    await aiEdit(ADDED, ADD);
    await waitFor(() => expect(status().textContent).toBe(count(ADDED.elements.length)));
    await aiEdit(REMOVED, REMOVE);
    await waitFor(() => expect(status().textContent).toBe(count(REMOVED.elements.length)));
    expect(REMOVED.elements.length).toBe(7);

    await user.click(screen.getByRole("button", { name: "되돌리기" }));
    await user.click(within(screen.getByTestId("undoDlg")).getByRole("button", { name: "되돌리기" }));
    await waitFor(() => expect(status().textContent).toBe(count(9)));
  });

  it.each(["ko", "en"] as const)("문구는 화면 언어의 카탈로그 값이다 (%s)", async (lang) => {
    act(() => setLanguage(lang));
    render(frame(editor()));
    await waitFor(() => expect(status().textContent).toBe(format("L_EDITOR_ELEMENTS", { n: 8 })));
    expect(status().textContent).toBe(lang === "ko" ? "요소 8개" : "Elements: 8");
  });

  it("편집기를 떠나면 상태줄에서 사라진다", async () => {
    const { rerender } = render(frame(editor()));
    await waitFor(() => expect(status().textContent).toBe(count(8)));
    rerender(frame(null));
    expect(status()).toBeEmptyDOMElement();
  });
});
