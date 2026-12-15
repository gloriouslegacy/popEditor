import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Design, Preset, ProjectMeta } from "../../domain";
import type { AiOverview, ProviderRowDto } from "../../ipc";
import { makeOverview, withConns } from "../../ipc/overview.testkit";
import type { ChatPane as Pane } from "./ChatPane";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted. settings 의 저장 명령은 불리면 안 된다(이번 요청만).
const m = vi.hoisted(() => ({
  settings: { get: vi.fn(), recheck: vi.fn(), setModel: vi.fn(), setOrder: vi.fn() },
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  projects: { recordEdit: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const row = (id: string, displayName: string, over: Partial<ProviderRowDto> = {}): ProviderRowDto => ({
  id,
  displayName,
  installed: true,
  login: "loggedIn",
  plan: "paid",
  imageInput: true,
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  choice: { model: null, effort: null, models: [], efforts: [] },
  ...over,
});

// Claude: 설정 모델·강도 있음. Codex: 모델·강도 목록 없음(강도 미지원). Gemini: 로그인 안 됨.
const OV = withConns(
  makeOverview({
    rows: [
      row("claude", "Claude", { choice: { model: "sonnet", effort: "medium", models: ["sonnet", "opus"], efforts: ["low", "medium", "high"] } }),
      row("codex", "ChatGPT/Codex"),
      row("agy", "Gemini/Antigravity", { login: "loggedOut", unusableReason: "loggedOut", dot: "gray" }),
    ],
  }),
);
const NONE: AiOverview = withConns({ ...OV, rows: OV.rows.map((r) => ({ ...r, unusableReason: "notInstalled" })), badge: "none", defaultProvider: null });
const CODEX_EXPIRED: AiOverview = withConns({
  ...OV,
  rows: OV.rows.map((r) => (r.id === "codex" ? { ...r, login: "expired", unusableReason: "expired", dot: "red" } : r)),
});
const DESIGN: Design = { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] };
const editMock = m.jobs.edit;
const user = userEvent.setup();

type Props = Parameters<typeof Pane>[0];

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러온다. overview null = 첫 상태 확인 전. */
async function load(overview: AiOverview | null = OV) {
  vi.resetModules();
  if (overview) m.settings.get.mockResolvedValue(overview);
  const settings = await import("../settings");
  const { ChatPane } = await import("./ChatPane");
  const { useEditJob } = await import("./useEditJob");
  if (overview) await settings.loadAiOverview();
  return { ChatPane, useEditJob, SettingsWindow: settings.SettingsWindow };
}

async function renderPane(over: Partial<Props> = {}, overview: AiOverview | null = OV) {
  const { ChatPane } = await load(overview);
  const props: Props = {
    entries: [],
    lastProvider: null,
    hasImage: false,
    text: "",
    onText: vi.fn(),
    busy: false,
    elapsed: 0,
    fail: null,
    onSend: vi.fn(),
    onCancel: vi.fn(),
    onRetry: vi.fn(),
    onOpenSettings: vi.fn(),
    ...over,
  };
  return { props, ChatPane, view: render(<ChatPane {...props} />) };
}

/** 실제 useEditJob 에 이은 대화 칸(ChatColumn 과 같은 연결) — jobs.edit 요청을 본다. withDialog 는 다시 확인 버튼용. */
async function renderWired({ lastProvider = null as string | null, withDialog = false } = {}) {
  const { ChatPane, useEditJob, SettingsWindow } = await load();
  function Wired() {
    const job = useEditJob({ projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 0, selected: null, onApply: vi.fn() });
    return (
      <ChatPane
        entries={[]}
        lastProvider={lastProvider}
        hasImage={false}
        text={job.text}
        onText={job.setText}
        busy={job.busy}
        elapsed={job.elapsed}
        fail={job.fail}
        onSend={job.send}
        onCancel={job.cancel}
        onRetry={job.retry}
        onOpenSettings={vi.fn()}
      />
    );
  }
  render(
    <>
      <Wired />
      {withDialog && <SettingsWindow open onClose={vi.fn()} onUpdateFound={vi.fn()} />}
    </>,
  );
}

const chip = () => screen.getByTestId<HTMLButtonElement>("connChip");
const popup = () => screen.queryByRole("dialog", { name: "연결과 모델" });
const pop = () => within(popup()!);
/** 칩 팝업을 열어 묶음 `conn` 의 줄 `row` 를 누른다(팝업이 닫혀 있을 때만 연다). */
async function pick(conn: string, row: string) {
  if (chip().getAttribute("aria-expanded") !== "true") await user.click(chip());
  await user.click(within(pop().getByRole("group", { name: new RegExp(`^${conn}`) })).getByRole("button", { name: row }));
}
const sendBtn = () => screen.getByRole("button", { name: "보내기" });
const saves = () => [m.settings.setModel, m.settings.setOrder].flatMap((f) => f.mock.calls);

async function typeAndSend(text: string) {
  await user.type(screen.getByLabelText("수정 요청"), text);
  await user.click(sendBtn());
}

beforeEach(() => {
  vi.clearAllMocks();
  editMock.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
  m.projects.recordEdit.mockResolvedValue({ id: "p1" } as ProjectMeta);
});

describe("연결 칩 기본값 (T7.9·T12.20)", () => {
  it.each([
    ["마지막 사용 연결이 사용 가능 → 그것, 모델 없으면 CLI 기본값", "codex", "Codex · CLI 기본값"],
    ["마지막 사용 연결 사용 불가 → 자동 + 자동 대상 설정 모델", "agy", "자동 · sonnet"],
    ["마지막 사용 연결이 목록에 없음 → 자동", "gone", "자동 · sonnet"],
    ["마지막 사용 없음 → 자동", null, "자동 · sonnet"],
  ])("%s", async (_, last, text) => {
    await renderPane({ lastProvider: last });
    expect(chip()).toHaveTextContent(text);
    expect(chip()).toHaveAttribute("aria-haspopup", "dialog");
  });

  it("마지막 사용 연결 사용 불가 → 자동 대상 id 로 보내고 choice 없음(jobs_edit 는 auto 를 받지 않음)", async () => {
    await renderWired({ lastProvider: "agy" });
    await typeAndSend("제목 크게");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", message: "제목 크게" });
    expect(editMock.mock.lastCall![0]).not.toHaveProperty("choice");
  });

  it("마지막 사용 연결로 보내면 그 연결의 설정값 choice", async () => {
    await renderWired({ lastProvider: "codex" });
    await typeAndSend("제목 크게");
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex", choice: { provider: "codex", model: null, effort: null } });
  });

  it("첫 확인 전 → 칩 확인 중·꺼짐, 보내기 비활성", async () => {
    await renderPane({ text: "가" }, null);
    expect(chip()).toHaveTextContent("확인 중…");
    expect(chip()).toBeDisabled();
    expect(sendBtn()).toBeDisabled();
  });

  it("쓸 수 있는 연결 없음 → 칩에 E_NO_PROVIDER 문구(화면에 한 번) + 설정 열기, 보내기 비활성", async () => {
    const { props } = await renderPane({ text: "가" }, NONE);
    expect(chip()).toHaveTextContent("사용할 수 있는 AI 제공자가 없습니다");
    expect(screen.getAllByText(/사용할 수 있는 AI 제공자가 없습니다/)).toHaveLength(1);
    expect(within(screen.getByTestId("composer")).queryByRole("alert")).toBeNull();
    expect(sendBtn()).toBeDisabled();
    await user.click(within(screen.getByTestId("composer")).getByRole("button", { name: "설정 열기" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
  });
});

describe("T5.11 상당: 직접 고른 연결이 사용 불가가 됨", () => {
  it("칩은 그 연결을 유지하고 보내기를 막고 문구·설정 열기, jobs.edit 0회(자동 전환 없음)", async () => {
    await renderWired({ withDialog: true });
    await user.type(screen.getByLabelText("수정 요청"), "가격 강조");
    await pick("Codex", "기본 모델 · CLI 기본값");
    m.settings.recheck.mockResolvedValueOnce(CODEX_EXPIRED);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(sendBtn()).toBeDisabled());
    expect(chip()).toHaveTextContent("Codex · CLI 기본값");
    const errs = screen.getAllByText(/Codex를 사용할 수 없습니다/);
    expect(errs).toHaveLength(1);
    expect(errs[0]).toHaveTextContent("E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요");
    expect(errs[0]).toHaveAttribute("role", "alert");
    expect(within(screen.getByTestId("composer")).getByRole("button", { name: "설정 열기" })).toBeInTheDocument();
    await user.click(sendBtn());
    expect(editMock).not.toHaveBeenCalled();
  });
});

describe("연결 칩 팝업", () => {
  it("쓸 수 없는 연결은 팝업에 없다", async () => {
    await renderPane();
    await user.click(chip());
    expect(pop().getAllByRole("heading").map((h) => h.textContent)).toEqual(["Claude구독", "Codex구독", "추론 강도"]);
  });

  it("모델 관리… → 설정 열기, 팝업 닫힘", async () => {
    const { props } = await renderPane();
    await user.click(chip());
    await user.click(pop().getByRole("button", { name: "모델 관리…" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
    expect(popup()).toBeNull();
  });

  it("Esc → 닫히고 칩으로 포커스", async () => {
    await renderPane();
    await user.click(chip());
    await user.keyboard("{Escape}");
    expect(popup()).toBeNull();
    expect(chip()).toHaveFocus();
  });

  it("칩 접근성 이름 = 팝업 이름 + 칩 글자", async () => {
    await renderPane();
    expect(chip()).toHaveAccessibleName("연결과 모델: 자동 · sonnet");
  });
});

describe("작업 중 (T7.12)", () => {
  it("작업 중 → 칩 끔", async () => {
    await renderPane({ busy: true });
    expect(chip()).toBeDisabled();
  });

  it("열린 채 작업 중이 되면 닫히고, 작업이 끝나도 다시 열리지 않는다", async () => {
    const { props, ChatPane, view } = await renderPane();
    await user.click(chip());
    view.rerender(<ChatPane {...props} busy />);
    expect(popup()).toBeNull();
    view.rerender(<ChatPane {...props} busy={false} />);
    expect(popup()).toBeNull();
    expect(chip()).toHaveAttribute("aria-expanded", "false");
  });
});

describe("연결 칩 → jobs.edit choice", () => {
  it("자동 그대로 → 자동 대상 id·choice 없음, 설정 저장 없음", async () => {
    await renderWired();
    await typeAndSend("제목 크게");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", message: "제목 크게" });
    expect(editMock.mock.lastCall![0]).not.toHaveProperty("choice");
    expect(saves()).toEqual([]);
  });

  it("모델·강도를 바꾸면 이번 요청에 choice, 작업 중 칩 끔, 다시 시도도 같은 choice", async () => {
    await renderWired();
    await pick("Claude", "opus");
    await user.click(pop().getByRole("button", { name: "높음" }));
    await typeAndSend("제목 크게");
    const choice = { provider: "claude", model: "opus", effort: "high" };
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", choice });
    expect(chip()).toBeDisabled();
    const onEvent = editMock.mock.lastCall![1];
    act(() => onEvent({ type: "started", jobId: "j1", provider: { id: "claude", name: "Claude" }, stepped: false }));
    act(() => onEvent({ type: "failed", error: { code: "E_TIMEOUT", message: "x", params: {} }, retryOther: null }));
    await user.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(editMock).toHaveBeenCalledTimes(2);
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", choice });
    expect(saves()).toEqual([]);
  });

  it("연결을 바꾸면 고친 모델은 버리고 그 연결의 설정값", async () => {
    await renderWired();
    await pick("Claude", "opus");
    await pick("Codex", "기본 모델 · CLI 기본값");
    expect(chip()).toHaveTextContent("Codex · CLI 기본값");
    await typeAndSend("가격 강조");
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex", choice: { provider: "codex", model: null, effort: null } });
  });
});

describe("예시 요청 → jobs.edit", () => {
  it("누르면 입력칸을 채우고(있던 글은 덮어씀) 포커스만, 보내지 않음", async () => {
    await renderWired();
    await user.type(screen.getByLabelText("수정 요청"), "이전 글");
    await user.click(screen.getByRole("button", { name: "가격을 눈에 띄게 강조" }));
    expect(screen.getByLabelText("수정 요청")).toHaveValue("가격을 눈에 띄게 강조");
    expect(screen.getByLabelText("수정 요청")).toHaveFocus();
    expect(editMock).not.toHaveBeenCalled();
  });
});
