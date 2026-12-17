import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Design, Preset, ProjectMeta } from "../../domain";
import type { AiOverview, settings } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import type { ChatPane as Pane } from "./ChatPane";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted. settings 의 저장 명령은 불리면 안 된다(이번 요청만).
const m = vi.hoisted(() => ({
  settings: { get: vi.fn(), recheck: vi.fn(), setModel: vi.fn() },
  jobs: { edit: vi.fn(), cancel: vi.fn() },
  projects: { recordEdit: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  ...m,
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

// Claude(기본 AI): 설정 모델·강도 있음. Codex: 모델·강도 목록 없음(강도 미지원). Gemini: 로그인 안 됨.
const CLAUDE = subConn("claude", { choice: { model: "sonnet", cliDefault: true, effort: "medium", models: ["sonnet", "opus"], efforts: ["low", "medium", "high"] } });
const OV = makeOverview({ ...subConns(CLAUDE, subConn("codex"), subConn("agy", { state: "loginNeeded" })), default: "claude" });
const NONE: AiOverview = {
  ...OV,
  default: null,
  ...subConns(...OV.conns.map((c): settings.ConnRow => ({ ...c, state: "notInstalled", lamp: "gray", direct: false }))),
};
const NO_DEFAULT = makeOverview({ ...subConns(...OV.conns), default: null });
const CODEX_EXPIRED: AiOverview = { ...OV, ...subConns(CLAUDE, subConn("codex", { state: "loginNeeded" }), subConn("agy", { state: "loginNeeded" })) };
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
    chips: [],
    onChips: vi.fn(),
    busy: false,
    elapsed: 0,
    fail: null,
    onSend: vi.fn(),
    onCancel: vi.fn(),
    onRetry: vi.fn(),
    onOpenSettings: vi.fn(),
    onOpenSkills: vi.fn(),
    ...over,
  };
  return { props, ChatPane, view: render(<ChatPane {...props} />) };
}

/** 실제 useEditJob 에 이은 대화 칸(ChatColumn 과 같은 연결) — jobs.edit 요청을 본다. withDialog 는 다시 확인 버튼용. */
async function renderWired({ lastProvider = null as string | null, withDialog = false, overview = OV } = {}) {
  const { ChatPane, useEditJob, SettingsWindow } = await load(overview);
  function Wired() {
    const job = useEditJob({ projectId: "p1", preset: {} as Preset, design: DESIGN, rev: 0, selected: null, onApply: vi.fn() });
    return (
      <ChatPane
        entries={[]}
        lastProvider={lastProvider}
        hasImage={false}
        text={job.text}
        onText={job.setText}
        chips={job.chips}
        onChips={job.setChips}
        busy={job.busy}
        elapsed={job.elapsed}
        fail={job.fail}
        onSend={job.send}
        onCancel={job.cancel}
        onRetry={job.retry}
        onOpenSettings={vi.fn()}
        onOpenSkills={vi.fn()}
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

const connBtn = () => screen.getByRole<HTMLButtonElement>("button", { name: /^연결:/ });
const modelBtn = () => screen.getByRole<HTMLButtonElement>("button", { name: /^모델·추론 강도:/ });
const menu = () => screen.queryByRole("menu");
/** 연결 메뉴를 열어 `conn` 줄을 누른다. */
async function pickConn(conn: string) {
  await user.click(connBtn());
  await user.click(screen.getByRole("menuitemradio", { name: new RegExp(`^${conn}`) }));
}
/** 모델 메뉴를 열어 모델 `model` 을 고른다. */
async function pickModel(model: string) {
  await user.click(modelBtn());
  await user.click(screen.getByRole("menuitemradio", { name: model }));
}
/** 모델 메뉴의 `추론 강도 >` 하위 메뉴에서 `effort` 를 고른다. */
async function pickEffort(effort: string) {
  await user.click(modelBtn());
  await user.click(screen.getByRole("menuitem", { name: /^추론 강도/ }));
  await user.click(screen.getByRole("menuitemradio", { name: effort }));
}
const sendBtn = () => screen.getByRole("button", { name: "보내기" });
const saves = () => m.settings.setModel.mock.calls;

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

describe("AiPick 처음 값 (T22.1)", () => {
  it.each([
    ["마지막 사용 연결이 사용 가능 → 그것, 모델 없으면 CLI 기본값", "codex", "Codex 구독", "CLI 기본값"],
    ["마지막 사용 연결 사용 불가 → 기본 AI + 그 설정 모델·강도", "agy", "Claude 구독", "sonnet보통"],
    ["마지막 사용 연결이 목록에 없음 → 기본 AI", "gone", "Claude 구독", "sonnet보통"],
    ["마지막 사용 없음 → 기본 AI", null, "Claude 구독", "sonnet보통"],
  ])("%s", async (_, last, conn, model) => {
    await renderPane({ lastProvider: last });
    expect(connBtn()).toHaveTextContent(conn);
    expect(modelBtn()).toHaveTextContent(model);
    expect(connBtn()).toHaveAttribute("aria-haspopup", "menu");
  });

  it("마지막 사용 연결 사용 불가 → 기본 AI id 와 그 연결의 설정값 choice 로 보냄", async () => {
    await renderWired({ lastProvider: "agy" });
    await typeAndSend("제목 크게");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({
      provider: "claude",
      message: "제목 크게",
      choice: { provider: "claude", model: "sonnet", effort: "medium" },
    });
  });

  it("마지막 사용 연결로 보내면 그 연결의 설정값 choice", async () => {
    await renderWired({ lastProvider: "codex" });
    await typeAndSend("제목 크게");
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex", choice: { provider: "codex", model: null, effort: null } });
  });

  it("마지막 사용 연결 사용 불가·기본 AI 없음 → `기본 AI 없음`, 모델 단추 없음", async () => {
    await renderPane({ lastProvider: "agy" }, NO_DEFAULT);
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(screen.queryByRole("button", { name: /^모델·추론 강도:/ })).toBeNull();
  });

  it("첫 확인 전 → 연결 단추 확인 중·꺼짐, 보내기 비활성", async () => {
    await renderPane({ text: "가" }, null);
    expect(connBtn()).toHaveTextContent("확인 중…");
    expect(connBtn()).toBeDisabled();
    expect(sendBtn()).toBeDisabled();
  });

  it("쓸 수 있는 연결·기본 AI 없음 → `기본 AI 없음`(alert 줄 없음) + 안내·설정 열기, 보내기 비활성", async () => {
    const { props } = await renderPane({ text: "가" }, NONE);
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(within(screen.getByTestId("composer")).queryByRole("alert")).toBeNull();
    expect(screen.getByText("설정에서 기본 AI 를 고르세요")).toBeInTheDocument();
    expect(sendBtn()).toBeDisabled();
    await user.click(within(screen.getByTestId("composer")).getByRole("button", { name: "설정 열기" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
  });
});

describe("T22.3 기본 AI 없음", () => {
  it("칩을 안 고름 → 보내기 끔·안내(alert 아님)·설정 열기 = 모델 관리…와 같은 onOpenSettings", async () => {
    const { props } = await renderPane({ text: "가" }, NO_DEFAULT);
    const field = within(screen.getByTestId("composer"));
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(sendBtn()).toBeDisabled();
    expect(field.getByText("설정에서 기본 AI 를 고르세요")).toBeInTheDocument();
    expect(field.queryByRole("alert")).toBeNull();
    expect(screen.queryByText(/E_NO_PROVIDER/)).toBeNull();
    await user.click(field.getByRole("button", { name: "설정 열기" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
  });

  it("칩에서 연결을 고르면 안내가 사라지고 그 연결로 바로 보냄", async () => {
    await renderWired({ overview: NO_DEFAULT });
    await user.type(screen.getByLabelText("수정 요청"), "가격 강조");
    expect(sendBtn()).toBeDisabled();
    await pickConn("Codex");
    expect(screen.queryByText("설정에서 기본 AI 를 고르세요")).toBeNull();
    expect(sendBtn()).toBeEnabled();
    await user.click(sendBtn());
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "codex", message: "가격 강조", choice: { provider: "codex", model: null, effort: null } });
  });
});

describe("T5.11 상당: 직접 고른 연결이 사용 불가가 됨", () => {
  it("연결 단추는 그 연결을 유지하고 보내기를 막고 문구·설정 열기, jobs.edit 0회(자동 전환 없음)", async () => {
    await renderWired({ withDialog: true });
    await user.type(screen.getByLabelText("수정 요청"), "가격 강조");
    await pickConn("Codex");
    m.settings.recheck.mockResolvedValueOnce(CODEX_EXPIRED);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(sendBtn()).toBeDisabled());
    expect(connBtn()).toHaveTextContent("Codex 구독로그인 필요");
    const errs = screen.getAllByText(/Codex를 사용할 수 없습니다/);
    expect(errs).toHaveLength(1);
    expect(errs[0]).toHaveTextContent("E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요");
    expect(errs[0]).toHaveAttribute("role", "alert");
    expect(within(screen.getByTestId("composer")).getByRole("button", { name: "설정 열기" })).toBeInTheDocument();
    await user.click(sendBtn());
    expect(editMock).not.toHaveBeenCalled();
  });
});

describe("T22.4 기본 AI 를 지금 못 씀", () => {
  it("마지막 사용 없음 → 다른 연결로 바꾸지 않고 칩은 이름 + 상태 글자, 보내기 막고 E_PROVIDER_UNUSABLE·jobs.edit 0회", async () => {
    await renderWired({ overview: { ...CODEX_EXPIRED, default: "codex" } });
    await user.type(screen.getByLabelText("수정 요청"), "가격 강조");
    expect(connBtn()).toHaveTextContent("Codex 구독로그인 필요");
    expect(sendBtn()).toBeDisabled();
    const field = within(screen.getByTestId("composer"));
    expect(field.getByRole("alert")).toHaveTextContent("E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요");
    expect(field.getByRole("button", { name: "설정 열기" })).toBeInTheDocument();
    await user.click(sendBtn());
    expect(editMock).not.toHaveBeenCalled();
  });
});

describe("AiPick 메뉴", () => {
  it("쓸 수 없는 연결은 연결 메뉴에서 꺼진 줄", async () => {
    await renderPane();
    await user.click(connBtn());
    expect(screen.getByRole("menuitemradio", { name: /^Antigravity 구독/ })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByRole("menuitemradio", { name: /^Codex 구독/ })).not.toHaveAttribute("aria-disabled");
  });

  it("모델 관리… → 설정 열기, 메뉴 닫힘", async () => {
    const { props } = await renderPane();
    await user.click(connBtn());
    await user.click(screen.getByRole("menuitem", { name: "모델 관리…" }));
    expect(props.onOpenSettings).toHaveBeenCalledOnce();
    expect(menu()).toBeNull();
  });

  it("Esc → 닫히고 연결 단추로 포커스", async () => {
    await renderPane();
    await user.click(connBtn());
    await user.keyboard("{Escape}");
    expect(menu()).toBeNull();
    expect(connBtn()).toHaveFocus();
  });

  it("단추 접근성 이름 = 단추 이름 + 보이는 글자", async () => {
    await renderPane();
    expect(connBtn()).toHaveAccessibleName("연결: Claude 구독");
    expect(modelBtn()).toHaveAccessibleName("모델·추론 강도: sonnet 보통");
  });
});

describe("작업 중 (T7.12)", () => {
  it("작업 중 → 연결·모델 단추 끔", async () => {
    await renderPane({ busy: true });
    expect(connBtn()).toBeDisabled();
    expect(modelBtn()).toBeDisabled();
  });

  it("열린 채 작업 중이 되면 닫히고, 작업이 끝나도 다시 열리지 않는다", async () => {
    const { props, ChatPane, view } = await renderPane();
    await user.click(connBtn());
    view.rerender(<ChatPane {...props} busy />);
    expect(menu()).toBeNull();
    view.rerender(<ChatPane {...props} busy={false} />);
    expect(menu()).toBeNull();
    expect(connBtn()).toHaveAttribute("aria-expanded", "false");
  });
});

describe("AiPick → jobs.edit choice", () => {
  it("처음 값 그대로 → 기본 AI id·그 연결의 설정값 choice, 설정 저장 없음", async () => {
    await renderWired();
    await typeAndSend("제목 크게");
    expect(editMock).toHaveBeenCalledOnce();
    expect(editMock.mock.lastCall![0]).toMatchObject({
      provider: "claude",
      message: "제목 크게",
      choice: { provider: "claude", model: "sonnet", effort: "medium" },
    });
    expect(saves()).toEqual([]);
  });

  it("모델·강도를 바꾸면 이번 요청에 choice, 작업 중 단추 끔, 다시 시도도 같은 choice", async () => {
    await renderWired();
    await pickModel("opus");
    await pickEffort("높음");
    await typeAndSend("제목 크게");
    const choice = { provider: "claude", model: "opus", effort: "high" };
    expect(editMock.mock.lastCall![0]).toMatchObject({ provider: "claude", choice });
    expect(connBtn()).toBeDisabled();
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
    await pickModel("opus");
    await pickConn("Codex");
    expect(connBtn()).toHaveTextContent("Codex 구독");
    expect(modelBtn()).toHaveTextContent("CLI 기본값");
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
