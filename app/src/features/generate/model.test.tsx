import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, JobEvent, presets, ProviderRef, settings } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted. settings 의 저장 명령은 불리면 안 된다(이번 요청만).
const m = vi.hoisted(() => ({
  settings: { get: vi.fn(), recheck: vi.fn(), setModel: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m.settings,
  jobs: m.jobs,
  presets: { list: vi.fn(async (): Promise<presets.PresetSummary[]> => [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }]) },
  templates: { list: vi.fn(async () => []) },
  fonts: { list: vi.fn(async () => []), layout: vi.fn() },
  assets: { import: vi.fn(), retainTmp: vi.fn(async () => null) },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ALL: settings.Effort[] = ["low", "medium", "high", "xhigh", "max"];
// Claude 설정 = Sonnet·높음, Codex = 강도 미지원, Gemini = CLI 기본값·보통. 기본 AI = Claude.
const CLAUDE_CONN = subConn("claude", {
  choice: { model: "claude-sonnet-5-5", cliDefault: true, effort: "high", models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"], efforts: ALL },
});
const AGY_CONN = subConn("agy", { choice: { model: null, cliDefault: true, effort: "medium", models: ["gemini-pro"], efforts: ["low", "medium"] } });
const OV = makeOverview({ ...subConns(CLAUDE_CONN, subConn("codex"), AGY_CONN), default: "claude" });
const NO_DEFAULT: AiOverview = { ...OV, default: null };
const AGY_DEFAULT: AiOverview = { ...OV, default: "agy" };
const CODEX_EXPIRED = makeOverview({ ...subConns(CLAUDE_CONN, subConn("codex", { state: "loginNeeded" }), AGY_CONN), default: "claude" });
const CODEX: ProviderRef = { id: "codex", name: "Codex" };
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const OPUS_MAX = { provider: "claude", model: "claude-opus-5-5", effort: "max" };
const CLAUDE_SET = { provider: "claude", model: "claude-sonnet-5-5", effort: "high" };

const user = userEvent.setup();
const connBtn = () => screen.getByRole("button", { name: /^연결:/ });
const modelBtn = () => screen.getByRole("button", { name: /^모델·추론 강도:/ });
/** 메뉴 단추가 닫혀 있으면 연다(줄을 고르면 메뉴가 닫힘). */
async function open(btn: HTMLElement) {
  if (btn.getAttribute("aria-expanded") !== "true") await user.click(btn);
}
async function pickConn(name: string) {
  await open(connBtn());
  await user.click(screen.getByRole("menuitemradio", { name: new RegExp(`^${name}`) }));
}
async function pickModel(name: string) {
  await open(modelBtn());
  await user.click(screen.getByRole("menuitemradio", { name }));
}
/** 모델 메뉴의 `추론 강도 >` 하위 메뉴를 연다. */
async function openEfforts() {
  await open(modelBtn());
  await user.click(screen.getByRole("menuitem", { name: /^추론 강도/ }));
  return within(screen.getByRole("menu", { name: "추론 강도" }));
}
async function pickEffort(name: string) {
  await user.click((await openEfforts()).getByRole("menuitemradio", { name }));
}
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const sent = () => m.jobs.generate.mock.lastCall![0];
const emit = (ev: JobEvent) => act(() => m.jobs.generate.mock.lastCall![1](ev));
const saves = () => m.settings.setModel.mock.calls;

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러온다. load = false 면 첫 상태 확인 전. withDialog 는 다시 확인 버튼용. */
async function renderScreen({ load = true, withDialog = false } = {}) {
  vi.resetModules();
  const { loadAiOverview, SettingsWindow } = await import("../settings");
  const { GenerateScreen } = await import("./index");
  if (load) await loadAiOverview();
  render(
    <>
      <GenerateScreen title="시안 생성" navigate={vi.fn()} />
      {withDialog && <SettingsWindow open onClose={vi.fn()} onUpdateFound={vi.fn()} />}
    </>,
  );
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await user.type(screen.getByLabelText("프롬프트"), "봄 세일");
}

async function submit() {
  const before = m.jobs.generate.mock.calls.length;
  await user.click(go());
  await waitFor(() => expect(m.jobs.generate).toHaveBeenCalledTimes(before + 1));
}

async function pickOpusMax() {
  await pickModel("claude-opus-5-5");
  await pickEffort("최대");
}

beforeEach(() => {
  vi.clearAllMocks();
  m.settings.get.mockResolvedValue(OV);
  m.jobs.generate.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
});

describe("T5.12(화면) 연결 칩으로 이번 요청만 모델·추론 강도", () => {
  it("기본은 기본 AI(F22)의 설정 모델·강도이고, 그대로 만들면 그 연결 설정값 choice 로 보낸다", async () => {
    await renderScreen();
    expect(connBtn()).toHaveTextContent("Claude 구독");
    expect(modelBtn()).toHaveTextContent("claude-sonnet-5-5높음");
    await submit();
    expect(sent()).toMatchObject({ provider: "claude", choice: CLAUDE_SET });
  });

  it("고른 연결·모델·강도로 요청 choice, 설정 저장 호출 없음", async () => {
    await renderScreen();
    await pickOpusMax();
    expect(modelBtn()).toHaveTextContent("claude-opus-5-5최대");
    await submit();
    expect(sent()).toMatchObject({ provider: "claude", choice: OPUS_MAX });
    expect(saves()).toEqual([]);
  });

  it("연결을 바꾸면 그 연결의 설정값으로 돌아가고, 다시 돌아와도 설정값", async () => {
    await renderScreen();
    await pickOpusMax();
    await pickConn("Antigravity 구독");
    expect(modelBtn()).toHaveTextContent("CLI 기본값보통");
    await pickConn("Claude 구독");
    expect(modelBtn()).toHaveTextContent("claude-sonnet-5-5높음");
    await submit();
    expect(sent()).toMatchObject({ provider: "claude", choice: CLAUDE_SET });
  });

  it("기본 AI 가 없으면 칩은 `기본 AI 없음`, 개요에 기본 AI 가 생기면 그 연결 설정값으로 보낸다", async () => {
    m.settings.get.mockResolvedValue(NO_DEFAULT);
    await renderScreen({ withDialog: true });
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    m.settings.recheck.mockResolvedValueOnce(AGY_DEFAULT);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(connBtn()).toHaveTextContent("Antigravity 구독"));
    await submit();
    expect(sent()).toMatchObject({ provider: "agy", choice: { provider: "agy", model: null, effort: "medium" } });
    expect(saves()).toEqual([]);
  });

  it("T5.11 화면: 고른 연결이 사용 불가가 되면 칩은 그 연결을 유지하고 만들기를 막는다(자동 전환 없음)", async () => {
    await renderScreen({ withDialog: true });
    await pickConn("Codex 구독");
    m.settings.recheck.mockResolvedValueOnce(CODEX_EXPIRED);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(go()).toBeDisabled());
    expect(connBtn()).toHaveTextContent("Codex 구독로그인 필요");
    const errs = screen.getAllByText(/Codex를 사용할 수 없습니다/);
    expect(errs).toHaveLength(1);
    expect(errs[0]).toHaveTextContent("E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요");
    expect(errs[0]).toHaveAttribute("role", "alert");
    expect(screen.getByRole("button", { name: "설정 열기" })).toBeInTheDocument();
    await user.click(go());
    expect(m.jobs.generate).not.toHaveBeenCalled();
  });

  it("첫 상태 확인 전에는 칩을 끄고 확인 중", async () => {
    m.settings.get.mockReturnValue(new Promise(() => {}));
    await renderScreen({ load: false });
    expect(connBtn()).toBeDisabled();
    expect(connBtn()).toHaveTextContent("확인 중…");
  });

  it("강도를 지원하지 않는 연결은 모델 메뉴에 추론 강도 줄이 없고, 지원하면 그 강도만", async () => {
    await renderScreen();
    await pickConn("Codex 구독");
    await open(modelBtn());
    expect(screen.queryByRole("menuitem", { name: /^추론 강도/ })).toBeNull();
    await pickConn("Antigravity 구독");
    await pickModel("gemini-pro");
    const levels = (await openEfforts()).getAllByRole("menuitemradio").map((b) => b.textContent);
    expect(levels).toEqual(["낮음", "보통"]);
  });
});

describe("T5.12(화면) 재시도·취소 때 모델·강도", () => {
  const fail = (retryOther: ProviderRef | null): JobEvent => ({
    type: "failed",
    error: { code: "E_LIMIT", message: "jobs_generate E_LIMIT", params: { provider: "Claude" } },
    retryOther,
  });
  const failAgain = () => {
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    emit(fail(CODEX));
    return screen.getByTestId("fail");
  };
  const retry = async (name: string) => {
    const before = m.jobs.generate.mock.calls.length;
    await user.click(within(failAgain()).getByRole("button", { name }));
    expect(m.jobs.generate).toHaveBeenCalledTimes(before + 1);
  };

  it("다시 시도는 이번 요청 값 유지, 다른 제공자로 재시도(T12.21 버튼에 대상 짧은 이름)는 choice 없이", async () => {
    await renderScreen();
    await pickOpusMax();
    await submit();
    await retry("다시 시도");
    expect(sent().choice).toEqual(OPUS_MAX);
    await retry("다른 AI 로 다시 (Codex)");
    expect(sent()).toMatchObject({ provider: "codex" });
    expect(sent().choice).toBeUndefined();
    expect(saves()).toEqual([]);
  });

  it("취소 뒤 폼으로 돌아와도 이번 요청 값 유지", async () => {
    await renderScreen();
    await pickOpusMax();
    await submit();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    expect(connBtn()).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "취소" }));
    emit({ type: "cancelled" });
    expect(modelBtn()).toHaveTextContent("claude-opus-5-5최대");
    await submit();
    expect(sent().choice).toEqual(OPUS_MAX);
  });
});
