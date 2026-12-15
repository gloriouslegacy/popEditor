import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, JobEvent, presets, ProviderRef, ProviderRowDto, settings } from "../../ipc";
import { makeOverview, withConns } from "../../ipc/overview.testkit";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted. settings 의 저장 명령은 불리면 안 된다(이번 요청만).
const m = vi.hoisted(() => ({
  settings: { get: vi.fn(), recheck: vi.fn(), setModel: vi.fn(), setOrder: vi.fn() },
  jobs: { generate: vi.fn(), cancel: vi.fn() },
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m.settings,
  jobs: m.jobs,
  presets: { list: vi.fn(async (): Promise<presets.PresetSummary[]> => [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }]) },
  templates: { list: vi.fn(async () => []) },
  fonts: { list: vi.fn(async () => []), layout: vi.fn() },
  assets: { import: vi.fn(), clearTmp: vi.fn(async () => null) },
  log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

const ALL: settings.Effort[] = ["low", "medium", "high", "xhigh", "max"];
const row = (id: string, displayName: string, choice: settings.ModelChoice): ProviderRowDto => ({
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
  choice,
});

// Claude 설정 = Sonnet·높음, Codex = 강도 미지원, Gemini = CLI 기본값·보통. 기본 = Claude.
const OV = withConns(
  makeOverview({
    rows: [
      row("claude", "Claude", { model: "claude-sonnet-5-5", effort: "high", models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"], efforts: ALL }),
      row("codex", "ChatGPT/Codex", { model: null, effort: null, models: [], efforts: [] }),
      row("agy", "Gemini/Antigravity", { model: null, effort: "medium", models: ["gemini-pro"], efforts: ["low", "medium"] }),
    ],
  }),
);
const AGY_FIRST: AiOverview = withConns({ ...OV, order: ["agy", "claude", "codex"], defaultProvider: "agy" });
const CODEX_EXPIRED: AiOverview = withConns({
  ...OV,
  rows: OV.rows.map((r) => (r.id === "codex" ? { ...r, login: "expired", unusableReason: "expired", dot: "red" } : r)),
});
const CODEX: ProviderRef = { id: "codex", name: "Codex" };
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const OPUS_MAX = { provider: "claude", model: "claude-opus-5-5", effort: "max" };
const CLAUDE_SET = { provider: "claude", model: "claude-sonnet-5-5", effort: "high" };

const user = userEvent.setup();
const chip = () => screen.getByTestId("connChip");
const pop = () => within(screen.getByRole("dialog", { name: "연결과 모델" }));
/** 칩 팝업을 열어 묶음 `conn` 의 줄 `row` 를 누른다(팝업이 닫혀 있을 때만 연다). */
async function pick(conn: string, row: string) {
  if (chip().getAttribute("aria-expanded") !== "true") await user.click(chip());
  await user.click(within(pop().getByRole("group", { name: new RegExp(`^${conn}`) })).getByRole("button", { name: row }));
}
const pickEffort = (name: string) => user.click(pop().getByRole("button", { name }));
const efforts = () => within(pop().getByRole("group", { name: "추론 강도" })).getAllByRole("button").map((b) => b.textContent);
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const sent = () => m.jobs.generate.mock.lastCall![0];
const emit = (ev: JobEvent) => act(() => m.jobs.generate.mock.lastCall![1](ev));
const saves = () => [m.settings.setModel, m.settings.setOrder].flatMap((f) => f.mock.calls);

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
  await pick("Claude", "claude-opus-5-5");
  await pickEffort("최대");
}

beforeEach(() => {
  vi.clearAllMocks();
  m.settings.get.mockResolvedValue(OV);
  m.jobs.generate.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
});

describe("T5.12(화면) 연결 칩으로 이번 요청만 모델·추론 강도", () => {
  it("기본은 자동(자동 대상의 설정 모델)이고, 그대로 만들면 auto·choice 없이 보낸다", async () => {
    await renderScreen();
    expect(chip()).toHaveTextContent("자동 · claude-sonnet-5-5");
    await submit();
    expect(sent().provider).toBe("auto");
    expect(sent()).not.toHaveProperty("choice");
  });

  it("고른 연결·모델·강도로 요청 choice, 설정 저장 호출 없음", async () => {
    await renderScreen();
    await pickOpusMax();
    expect(chip()).toHaveTextContent("Claude · claude-opus-5-5");
    await submit();
    expect(sent()).toMatchObject({ provider: "claude", choice: OPUS_MAX });
    expect(saves()).toEqual([]);
  });

  it("연결을 바꾸면 그 연결의 설정값으로 돌아가고, 다시 돌아와도 설정값", async () => {
    await renderScreen();
    await pickOpusMax();
    await pick("Antigravity", "기본 모델 · CLI 기본값");
    expect(chip()).toHaveTextContent("Antigravity · CLI 기본값");
    await pick("Claude", "기본 모델 · claude-sonnet-5-5");
    expect(pop().getByRole("button", { name: "기본" })).toHaveAttribute("aria-pressed", "true");
    await submit();
    expect(sent()).toMatchObject({ provider: "claude", choice: CLAUDE_SET });
  });

  it("자동이면 칩이 지금 자동 대상을 따라가고 choice 없이 보낸다", async () => {
    await renderScreen({ withDialog: true });
    m.settings.recheck.mockResolvedValueOnce(AGY_FIRST);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(chip()).toHaveTextContent("자동 · CLI 기본값"));
    await submit();
    expect(sent().provider).toBe("auto");
    expect(sent()).not.toHaveProperty("choice");
    expect(saves()).toEqual([]);
  });

  it("T5.11 화면: 고른 연결이 사용 불가가 되면 칩은 그 연결을 유지하고 만들기를 막는다(자동 전환 없음)", async () => {
    await renderScreen({ withDialog: true });
    await pick("Codex", "기본 모델 · CLI 기본값");
    m.settings.recheck.mockResolvedValueOnce(CODEX_EXPIRED);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(go()).toBeDisabled());
    expect(chip()).toHaveTextContent("Codex · CLI 기본값");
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
    expect(chip()).toBeDisabled();
    expect(chip()).toHaveTextContent("확인 중…");
  });

  it("강도를 지원하지 않는 연결은 강도 버튼이 기본뿐", async () => {
    await renderScreen();
    await pick("Codex", "기본 모델 · CLI 기본값");
    expect(efforts()).toEqual(["기본"]);
    await pick("Antigravity", "gemini-pro");
    expect(efforts()).toEqual(["기본", "낮음", "보통"]);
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
    await retry("다른 제공자로 재시도 (Codex)");
    expect(sent()).toMatchObject({ provider: "codex" });
    expect(sent().choice).toBeUndefined();
    expect(saves()).toEqual([]);
  });

  it("취소 뒤 폼으로 돌아와도 이번 요청 값 유지", async () => {
    await renderScreen();
    await pickOpusMax();
    await submit();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    expect(chip()).toBeDisabled();
    const cancel = within(screen.getByTestId("progress")).getByRole("button", { name: "취소" });
    await waitFor(() => expect(cancel).toBeEnabled());
    await user.click(cancel);
    emit({ type: "cancelled" });
    expect(chip()).toHaveTextContent("Claude · claude-opus-5-5");
    await submit();
    expect(sent().choice).toEqual(OPUS_MAX);
  });
});
