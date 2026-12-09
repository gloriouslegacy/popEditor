import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, JobEvent, presets, ProviderRef, ProviderRowDto, settings } from "../../ipc";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted. settings 의 저장 명령은 불리면 안 된다(이번 요청만).
const m = vi.hoisted(() => ({
  settings: { get: vi.fn(), recheck: vi.fn(), setModel: vi.fn(), setOrder: vi.fn(), setAuth: vi.fn() },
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
  auth: "account",
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  choice,
});

// Claude 설정 = Sonnet·높음, Codex = 강도 미지원, Gemini = CLI 기본값·보통. 기본 = Claude.
const OV: AiOverview = {
  rows: [
    row("claude", "Claude", { model: "claude-sonnet-5-5", effort: "high", models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"], efforts: ALL }),
    row("codex", "ChatGPT/Codex", { model: null, effort: null, models: [], efforts: [] }),
    row("agy", "Gemini/Antigravity", { model: null, effort: "medium", models: ["gemini-pro"], efforts: ["low", "medium"] }),
  ],
  order: ["claude", "codex", "agy"],
  badge: "provider",
  defaultProvider: "claude",
};
const AGY_FIRST: AiOverview = { ...OV, order: ["agy", "claude", "codex"], defaultProvider: "agy" };
const CODEX: ProviderRef = { id: "codex", name: "ChatGPT/Codex" };
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const OPUS_MAX = { provider: "claude", model: "claude-opus-5-5", effort: "max" };

const user = userEvent.setup();
const model = () => screen.getByTestId<HTMLSelectElement>("model");
const effort = () => screen.getByTestId<HTMLSelectElement>("effort");
const shown = () => [model().value, effort().value];
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const sent = () => m.jobs.generate.mock.lastCall![0];
const emit = (ev: JobEvent) => act(() => m.jobs.generate.mock.lastCall![1](ev));
const saves = () => [m.settings.setModel, m.settings.setOrder, m.settings.setAuth].flatMap((f) => f.mock.calls);

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러온다. load = false 면 첫 상태 확인 전. withDialog 는 다시 확인 버튼용. */
async function renderScreen({ load = true, withDialog = false } = {}) {
  vi.resetModules();
  const { loadAiOverview, SettingsDialog } = await import("../settings");
  const { GenerateScreen } = await import("./index");
  if (load) await loadAiOverview();
  render(
    <>
      <GenerateScreen title="시안 생성" navigate={vi.fn()} />
      {withDialog && <SettingsDialog open onClose={vi.fn()} />}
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
  await user.selectOptions(model(), "claude-opus-5-5");
  await user.selectOptions(effort(), "max");
}

beforeEach(() => {
  vi.clearAllMocks();
  m.settings.get.mockResolvedValue(OV);
  m.jobs.generate.mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  m.jobs.cancel.mockResolvedValue(null);
});

describe("T5.12(화면) 이번 요청만 모델·추론 강도", () => {
  it("실행할 제공자(자동 = 기본 제공자)의 설정값을 보이고, 바꾸지 않으면 choice 없이 보낸다", async () => {
    await renderScreen();
    expect(shown()).toEqual(["claude-sonnet-5-5", "high"]);
    expect(within(model()).getAllByRole("option").map((o) => o.textContent)).toEqual(["CLI 기본값", "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]);
    await submit();
    expect(sent().provider).toBe("auto");
    expect(sent()).not.toHaveProperty("choice");
  });

  it("바꾸면 요청에 choice(표시 제공자·모델·강도), 설정 저장 호출 없음", async () => {
    await renderScreen();
    await pickOpusMax();
    expect(shown()).toEqual(["claude-opus-5-5", "max"]);
    await submit();
    expect(sent()).toMatchObject({ provider: "auto", choice: OPUS_MAX });
    expect(saves()).toEqual([]);
  });

  it("CLI 기본값으로 바꾸면 model null", async () => {
    await renderScreen();
    await user.selectOptions(model(), "");
    await submit();
    expect(sent().choice).toEqual({ provider: "claude", model: null, effort: "high" });
  });

  it("제공자를 바꾸면 그 제공자의 설정값으로 돌아가고, 다시 돌아와도 설정값", async () => {
    await renderScreen();
    await pickOpusMax();
    await user.selectOptions(screen.getByTestId("prov"), "agy");
    expect(shown()).toEqual(["", "medium"]);
    await user.selectOptions(screen.getByTestId("prov"), "claude");
    expect(shown()).toEqual(["claude-sonnet-5-5", "high"]);
    // 자동(Claude)에서 Claude 를 직접 골라도 제공자 칸을 바꾼 것이라 설정값으로.
    await user.selectOptions(screen.getByTestId("prov"), "");
    await pickOpusMax();
    await user.selectOptions(screen.getByTestId("prov"), "claude");
    expect(shown()).toEqual(["claude-sonnet-5-5", "high"]);
    await submit();
    expect(sent()).toMatchObject({ provider: "claude" });
    expect(sent()).not.toHaveProperty("choice");
  });

  it("자동 대상(기본 제공자)이 바뀌면 바꾼 값을 버리고 새 대상의 설정값", async () => {
    await renderScreen({ withDialog: true });
    await pickOpusMax();
    m.settings.recheck.mockResolvedValueOnce(AGY_FIRST).mockResolvedValueOnce(OV);
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(shown()).toEqual(["", "medium"]));
    fireEvent.click(screen.getByTestId("recheck"));
    await waitFor(() => expect(shown()).toEqual(["claude-sonnet-5-5", "high"]));
    await submit();
    expect(sent()).not.toHaveProperty("choice");
    expect(saves()).toEqual([]);
  });

  it("첫 상태 확인 전에는 두 칸을 끈다", async () => {
    m.settings.get.mockReturnValue(new Promise(() => {}));
    await renderScreen({ load: false });
    expect(model()).toBeDisabled();
    expect(effort()).toBeDisabled();
    expect(model()).toHaveTextContent("확인 중");
  });

  it("강도를 지원하지 않는 제공자는 강도 칸을 끄고 지원 안 함", async () => {
    await renderScreen();
    await user.selectOptions(screen.getByTestId("prov"), "codex");
    expect(model()).toBeEnabled();
    expect(effort()).toBeDisabled();
    expect(within(effort()).getAllByRole("option").map((o) => o.textContent)).toEqual(["지원 안 함"]);
  });
});

describe("T5.12(화면) 재시도·취소 때 모델·강도", () => {
  const fail = (retryOther: ProviderRef | null, retryKey: boolean): JobEvent => ({
    type: "failed",
    error: { code: "E_LIMIT", message: "jobs_generate E_LIMIT", params: { provider: "Claude" } },
    retryOther,
    retryKey,
  });
  const failAgain = () => {
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    emit(fail(CODEX, true));
    return screen.getByTestId("fail");
  };
  const retry = async (name: string) => {
    const before = m.jobs.generate.mock.calls.length;
    await user.click(within(failAgain()).getByRole("button", { name }));
    expect(m.jobs.generate).toHaveBeenCalledTimes(before + 1);
  };

  it("다시 시도·API 키로 재시도는 이번 요청 값 유지, 다른 제공자로 재시도는 choice 없이", async () => {
    await renderScreen();
    await pickOpusMax();
    await submit();
    await retry("다시 시도");
    expect(sent().choice).toEqual(OPUS_MAX);
    await retry("API 키로 재시도");
    expect(sent()).toMatchObject({ authOverride: "apiKey", choice: OPUS_MAX });
    await retry("다른 제공자로 재시도 (ChatGPT/Codex)");
    expect(sent()).toMatchObject({ provider: "codex" });
    expect(sent().choice).toBeUndefined();
    expect(saves()).toEqual([]);
  });

  it("취소 뒤 폼으로 돌아와도 이번 요청 값 유지", async () => {
    await renderScreen();
    await pickOpusMax();
    await submit();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    const cancel = within(screen.getByTestId("progress")).getByRole("button", { name: "취소" });
    await waitFor(() => expect(cancel).toBeEnabled());
    await user.click(cancel);
    emit({ type: "cancelled" });
    expect(shown()).toEqual(["claude-opus-5-5", "max"]);
    await submit();
    expect(sent().choice).toEqual(OPUS_MAX);
  });
});
