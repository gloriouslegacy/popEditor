import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, asAppError, assets, fonts, jobs, presets, settings, templates, type JobEvent, type ProviderRef } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { format } from "../../ui/messages";
import { loadAiOverview, refreshUsageOf } from "../settings";
import { GenerateScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../ipc")>();
  return {
    ...actual,
    asAppError: vi.fn(actual.asAppError),
    presets: { list: vi.fn() },
    templates: { list: vi.fn() },
    fonts: { list: vi.fn(), layout: vi.fn() },
    assets: { import: vi.fn(), retainTmp: vi.fn() },
    jobs: { generate: vi.fn(), cancel: vi.fn() },
    settings: { get: vi.fn() },
    log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
  };
});
vi.mock("../settings", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../settings")>()),
  refreshUsageOf: vi.fn(),
}));

const PRESETS: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const GEMINI: ProviderRef = { id: "agy", name: "Gemini/Antigravity" };
const KEY = `${"ab".repeat(32)}.png`;
const user = userEvent.setup({ applyAccept: false });
const navigate = vi.fn();
const unsubscribe = vi.fn();
const generateMock = vi.mocked(jobs.generate);
const cancelMock = vi.mocked(jobs.cancel);

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(settings.get).mockResolvedValue(makeOverview({ ...subConns(subConn("claude")), default: "claude" }));
  await loadAiOverview();
  vi.mocked(presets.list).mockResolvedValue(PRESETS);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(assets.import).mockImplementation(async (f) => ({ key: KEY, name: f.name, mime: "image/png", w: 10, h: 10 }));
  vi.mocked(assets.retainTmp).mockResolvedValue(null);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe });
  cancelMock.mockResolvedValue(null);
});

const go = () => screen.getByRole("button", { name: "시안 만들기" });
/** 생성 중 입력 카드 단추(= go 와 같은 요소, T21.11). */
const stop = () => screen.getByRole("button", { name: "취소" });
/** 가짜 Channel: 마지막 generate 호출의 onEvent 로 이벤트를 보낸다. */
const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const sent = () => generateMock.mock.lastCall![0];
const failed = (code: string, params: Record<string, string>, retryOther: ProviderRef | null = null): JobEvent => ({
  type: "failed",
  error: { code, message: `jobs_generate ${code}`, params },
  retryOther,
});
const failPanel = () => screen.getByTestId("fail");
const buttonsIn = (el: HTMLElement) => within(el).getAllByRole("button").map((b) => b.textContent);

async function renderAndSubmit(prompt = "봄 세일") {
  const view = render(<GenerateScreen title="시안 생성" navigate={navigate} />);
  await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
  await user.type(screen.getByLabelText("프롬프트"), prompt);
  await user.click(go());
  await waitFor(() => expect(generateMock).toHaveBeenCalled());
  return view;
}

/** 시작 → (제공자 결정) → 실패. */
async function failWith(ev: JobEvent) {
  await renderAndSubmit();
  emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
  emit(ev);
  return failPanel();
}

// 시안 비교 목록은 앱 전체 하나라, 목록이 없는 처음 상태는 성공 결과를 내는 테스트보다 먼저 본다.
describe("F21 시안 비교 목록이 없을 때 빈 상태", () => {
  const empty = () => screen.queryByTestId("resultEmpty");

  it("처음에는 빈 상태를 보이고 상태 줄은 숨긴다", async () => {
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
    expect(empty()).toBeInTheDocument();
    expect(screen.getByTestId("state").parentElement).toHaveClass("vh");
  });

  it("생성 중·실패 때는 빈 상태가 없다", async () => {
    await renderAndSubmit();
    expect(empty()).toBeNull();
    emit(failed("E_TIMEOUT", { provider: "Claude" }));
    expect(failPanel()).toBeInTheDocument();
    expect(empty()).toBeNull();
  });

  it("취소로 끝나면 빈 상태와 함께 상태 줄이 보인다", async () => {
    await renderAndSubmit();
    emit({ type: "cancelled" });
    expect(empty()).toBeInTheDocument();
    expect(screen.getByTestId("state").parentElement).not.toHaveClass("vh");
  });
});

describe("T6.1(화면) 원인별 코드·메시지", () => {
  const RETRY = ["다시 시도"];
  const RETRY_SETTINGS = ["다시 시도", "설정 열기"];
  it.each([
    ["E_CLI_MISSING", {}, "Claude CLI 가 설치돼 있지 않습니다. 설정에서 설치 안내를 확인하세요", RETRY_SETTINGS],
    ["E_LOGIN", {}, "Claude 로그인이 필요합니다. 설정에서 로그인한 뒤 다시 시도하세요", RETRY_SETTINGS],
    ["E_LIMIT", {}, "Claude 사용 한도에 도달했습니다(무료 계정 한도 포함)", RETRY],
    ["E_NETWORK", {}, "AI 서버에 연결할 수 없습니다. 인터넷 연결을 확인하세요", RETRY],
    ["E_AI_BUSY", {}, "Claude AI 서버가 바쁩니다. 잠시 뒤 다시 시도하세요", RETRY],
    ["E_BAD_RESPONSE", {}, "Claude 응답을 시안으로 바꾸지 못했습니다", RETRY],
    ["E_TIMEOUT", {}, "Claude 응답이 180초 안에 오지 않았습니다", RETRY],
    ["E_KEY", {}, "Claude API 키가 거부되었습니다. 설정에서 키를 확인하세요", RETRY_SETTINGS],
    ["E_KEY_READ", {}, "Claude API 키를 읽을 수 없습니다. 설정에서 잠금을 풀거나 키를 확인하세요", RETRY_SETTINGS],
    ["E_CLI", { detail: "segfault at 0x0" }, "Claude 오류: segfault at 0x0", RETRY],
  ])("%s → 코드: 메시지, 버튼", async (code, extra, text, buttons) => {
    const panel = await failWith(failed(code, { provider: "Claude", ...extra }));
    expect(panel).toHaveAttribute("role", "alert");
    expect(panel).toHaveTextContent("시안을 만들지 못했습니다");
    expect(panel).toHaveTextContent(`${code}: ${text}`);
    expect(buttonsIn(panel)).toEqual(buttons);
    expect(screen.queryByTestId("progress")).toBeNull();
  });

  it.each(["E_CLI_MISSING", "E_LOGIN", "E_KEY", "E_KEY_READ"])("설정을 가리키는 %s → 설정 열기를 누르면 설정 화면", async (code) => {
    const panel = await failWith(failed(code, { provider: "Claude" }));
    await user.click(within(panel).getByRole("button", { name: "설정 열기" }));
    expect(navigate).toHaveBeenCalledWith("settings");
  });

  it("E_CANCELLED(취소)는 실패 화면 없이 폼으로, 상태 줄에 취소했습니다", async () => {
    await renderAndSubmit();
    emit({ type: "cancelled" });
    expect(screen.queryByTestId("fail")).toBeNull();
    expect(screen.getByTestId("state")).toHaveTextContent("취소했습니다");
  });

  it.each([
    ["E_NO_PROVIDER", {}, "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다"],
    ["E_PROVIDER_UNUSABLE", { provider: "Claude", status: "무료 계정 사용 불가" }, "E_PROVIDER_UNUSABLE: Claude를 사용할 수 없습니다: 무료 계정 사용 불가"],
  ])("F5 %s → 설정 열기만, 누르면 설정 화면", async (code, params, text) => {
    await renderAndSubmit();
    emit(failed(code, params));
    expect(failPanel()).toHaveTextContent(text);
    expect(buttonsIn(failPanel())).toEqual(["설정 열기"]);
    await user.click(within(failPanel()).getByRole("button", { name: "설정 열기" }));
    expect(navigate).toHaveBeenCalledWith("settings");
  });

  it("요청 경계에서 거부(throw)되면 그 오류로 실패, AppError 가 아닌 값만 E_IPC 로그", async () => {
    // E_IPC 로그 줄 자체는 ipc.test 의 asAppError 가 검사한다 — 여기서는 바꾸지 않고 돌려줬는지(=로그 없음)와 인자만.
    const tooMany = new AppError("E_TOO_MANY", "jobs_generate E_TOO_MANY", { field: "작업", n: "1" });
    generateMock.mockRejectedValueOnce(tooMany);
    await renderAndSubmit();
    expect(await screen.findByTestId("fail")).toHaveTextContent("E_TOO_MANY: 작업은(는) 최대 1개입니다");
    expect(asAppError).toHaveLastReturnedWith(tooMany);
    generateMock.mockRejectedValueOnce("boom");
    await user.click(within(failPanel()).getByRole("button", { name: "다시 시도" }));
    await waitFor(() => expect(failPanel()).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (jobs_generate)"));
    expect(asAppError).toHaveBeenLastCalledWith("boom", "jobs_generate", "generate");
  });
});

describe("T6.5(화면) 다른 제공자로 재시도", () => {
  const other = (provider: string) => format("L_GEN_RETRY_OTHER", { provider });

  it("대상이 없으면 버튼을 숨긴다", async () => {
    const panel = await failWith(failed("E_LIMIT", { provider: "Claude" }, null));
    const head = other("").split("(")[0];
    expect(within(panel).queryByRole("button", { name: (n) => n.startsWith(head) })).toBeNull();
  });

  it("대상이 있으면 이름과 함께 보이고, 누르면 그 제공자로 같은 요청", async () => {
    const panel = await failWith(failed("E_LIMIT", { provider: "Claude" }, GEMINI));
    expect(buttonsIn(panel)).toEqual(["다시 시도", other("Gemini/Antigravity")]);
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: other("Gemini/Antigravity") }));
    expect(generateMock).toHaveBeenCalledTimes(2);
    expect(sent()).toEqual({ ...first, provider: "agy", choice: undefined });
    expect(screen.getByTestId("progress")).toBeInTheDocument();
  });
});

describe("다시 시도", () => {
  it("같은 요청을 그대로 보낸다", async () => {
    const panel = await failWith(failed("E_TIMEOUT", { provider: "Claude" }));
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: "다시 시도" }));
    expect(sent()).toEqual(first);
  });
});

describe("진행·실패 전환 때 포커스", () => {
  it("진행이 시작되면 취소로, 취소되면 시안 만들기로", async () => {
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
    // Enter 로 보내면 입력칸이 잠기므로 포커스는 효과가 옮긴 것이다.
    await user.type(screen.getByLabelText("프롬프트"), "봄 세일{Enter}");
    await waitFor(() => expect(stop()).toHaveFocus());
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    await user.click(stop());
    emit({ type: "cancelled" });
    expect(go()).toHaveFocus();
  });

  it("실패하면 실패 묶음의 첫 버튼으로", async () => {
    await failWith(failed("E_LIMIT", { provider: "Claude" }, GEMINI));
    expect(within(failPanel()).getByRole("button", { name: "다시 시도" })).toHaveFocus();
  });

  it("F5 실행 전 거부면 설정 열기로", async () => {
    await renderAndSubmit();
    emit(failed("E_NO_PROVIDER", {}));
    expect(within(failPanel()).getByRole("button", { name: "설정 열기" })).toHaveFocus();
  });

  it("결과가 오면 시안 만들기로", async () => {
    await renderAndSubmit();
    await waitFor(() => expect(stop()).toHaveFocus());
    emit({ type: "done", requested: 1, provider: CLAUDE, preset: {}, designs: [] } as unknown as JobEvent);
    expect(go()).toHaveFocus();
  });
});

describe("T21.11 입력 카드 단추 하나 = 만들기 ↔ 취소", () => {
  it("보내기 이름은 시안 만들기, 생성 중 같은 단추가 취소, 누르면 jobs.cancel 1회, 진행 상자에는 취소 단추 없음", async () => {
    await renderAndSubmit();
    const btn = stop();
    expect(within(screen.getByTestId("progress")).queryByRole("button")).toBeNull();
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    await user.click(btn);
    await user.click(btn);
    expect(cancelMock).toHaveBeenCalledTimes(1);
    expect(cancelMock).toHaveBeenCalledWith("j1");
    emit({ type: "cancelled" });
    expect(go()).toBe(btn);
  });

  /** 작업 ID 응답을 붙잡아 둔 채 보내고, 그 사이 취소를 두 번 누른다. */
  async function stopBeforeId() {
    let settle!: { resolve: (h: { jobId: string; unsubscribe: () => void }) => void; reject: (e: unknown) => void };
    generateMock.mockReturnValueOnce(new Promise((resolve, reject) => (settle = { resolve, reject })));
    await renderAndSubmit();
    await user.click(stop());
    await user.click(stop());
    expect(cancelMock).not.toHaveBeenCalled();
    return settle;
  }

  it.each([
    ["응답 먼저", false],
    ["started 먼저", true],
  ])("작업 ID 전에 누른 취소는 ID 가 오면 jobs.cancel 정확히 1회(%s)", async (_, startedFirst) => {
    const settle = await stopBeforeId();
    if (startedFirst) emit({ type: "started", jobId: "j2", provider: CLAUDE, stepped: false });
    await act(async () => settle.resolve({ jobId: "j2", unsubscribe }));
    if (!startedFirst) emit({ type: "started", jobId: "j2", provider: CLAUDE, stepped: false });
    expect(cancelMock).toHaveBeenCalledTimes(1);
    expect(cancelMock).toHaveBeenCalledWith("j2");
    await user.click(stop());
    expect(cancelMock).toHaveBeenCalledTimes(1);
  });

  it("작업 ID 전에 취소를 눌렀는데 요청이 실패하면 jobs.cancel 을 보내지 않는다", async () => {
    const settle = await stopBeforeId();
    await act(async () => settle.reject(new AppError("E_TOO_MANY", "jobs_generate E_TOO_MANY", { field: "작업", n: "1" })));
    expect(await screen.findByTestId("fail")).toHaveTextContent("E_TOO_MANY");
    expect(cancelMock).not.toHaveBeenCalled();
  });
});

describe("T6.7(화면) 진행·취소·입력 보존", () => {
  it("진행 중에는 만들기 버튼과 폼을 잠그고 제공자·경과·재요청을 보인다", async () => {
    await renderAndSubmit();
    expect(screen.queryByRole("button", { name: "시안 만들기" })).toBeNull();
    expect(screen.getByLabelText("프롬프트")).toBeDisabled();
    expect(screen.getByTestId("state")).toHaveTextContent("시안을 만들고 있습니다.");
    const progress = screen.getByTestId("progress");
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    expect(progress).toHaveTextContent("시안을 만드는 중");
    expect(progress).toHaveTextContent("Claude");
    expect(progress).toHaveTextContent("0초");
    emit({ type: "retrying", reason: "badResponse" });
    expect(progress).toHaveTextContent("응답을 시안으로 바꾸지 못해 한 번 더 요청하고 있습니다.");
    await user.click(stop());
    expect(generateMock).toHaveBeenCalledTimes(1);
  });

  it("취소 → cancel(작업 ID) → cancelled 이벤트로 폼 복귀, 입력·첨부·시안 수 그대로", async () => {
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await screen.findByRole("option", { name: "본관 1F 세로 DID, 1080×1920" });
    await user.upload(screen.getByTestId("fileInput"), new File(["x"], "상품.png"));
    await waitFor(() => expect(within(screen.getByTestId("attachments")).getByText("상품.png")).toBeInTheDocument());
    await user.type(screen.getByLabelText("프롬프트"), "봄 세일 30%");
    await user.click(screen.getByRole("button", { name: "2" }));
    await user.click(go());
    expect(sent()).toMatchObject({ prompt: "봄 세일 30%", count: 2, attachments: [KEY], provider: "claude", choice: { provider: "claude", model: null, effort: null } });
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    await user.click(stop());
    expect(cancelMock).toHaveBeenCalledWith("j1");
    emit({ type: "cancelled" });
    expect(screen.queryByTestId("progress")).toBeNull();
    expect(unsubscribe).toHaveBeenCalled();
    expect(screen.getByLabelText("프롬프트")).toHaveValue("봄 세일 30%");
    expect(within(screen.getByTestId("attachments")).getByText("상품.png")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "2" })).toHaveAttribute("aria-pressed", "true");
    expect(go()).toBeEnabled();
    expect(assets.retainTmp).not.toHaveBeenCalled();
  });

  it("실패 뒤에도 입력이 그대로이고 다시 만들 수 있다", async () => {
    await failWith(failed("E_LIMIT", { provider: "Claude" }));
    expect(screen.getByLabelText("프롬프트")).toHaveValue("봄 세일");
    expect(go()).toBeEnabled();
  });

  it("취소 요청이 실패하면 진행 화면에 원인을 두고 다시 누를 수 있다", async () => {
    cancelMock.mockRejectedValueOnce(new AppError("E_IPC", "jobs_cancel E_IPC", { cmd: "jobs_cancel" }));
    await renderAndSubmit();
    const progress = screen.getByTestId("progress");
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    await user.click(stop());
    await waitFor(() => expect(within(progress).getByRole("alert")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (jobs_cancel)"));
    await user.click(stop());
    expect(cancelMock).toHaveBeenCalledTimes(2);
  });

  it("done 이면 시안을 상태에 담고 상태 줄에 개수", async () => {
    await renderAndSubmit();
    const design = { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] };
    const variant = { design, templateId: "t", templateName: "세일 세로", warnings: [], imageAsText: false };
    emit({ type: "done", requested: 3, provider: CLAUDE, preset: { brand: { logos: [] } }, designs: [variant, variant] } as unknown as JobEvent);
    expect(screen.queryByTestId("progress")).toBeNull();
    expect(screen.getByTestId("state")).toHaveTextContent("3개 중 2개를 만들었습니다");
    expect(unsubscribe).toHaveBeenCalled();
  });

  it.each<[string, JobEvent, string[][]]>([
    ["done", { type: "done", requested: 1, provider: CLAUDE, preset: {}, designs: [] } as unknown as JobEvent, [["claude"]]],
    ["failed", failed("E_TIMEOUT", {}), []],
    ["cancelled", { type: "cancelled" }, []],
  ])("F13 %s 이면 그 연결 사용량 다시 묻기 %j", async (_, ev, calls) => {
    await renderAndSubmit();
    emit(ev);
    expect(vi.mocked(refreshUsageOf).mock.calls).toEqual(calls);
  });

  it("진행 중 화면을 떠나면 구독을 끊고 작업을 멈춘다, 늦게 온 이벤트는 무시", async () => {
    const view = await renderAndSubmit();
    // 응답(작업 ID)을 받은 뒤에 떠난다.
    await act(async () => {
      await generateMock.mock.results[0]!.value;
    });
    const onEvent = generateMock.mock.lastCall![1];
    view.unmount();
    expect(unsubscribe).toHaveBeenCalled();
    expect(cancelMock).toHaveBeenCalledWith("j1");
    act(() => onEvent({ type: "cancelled" }));
  });

  it("응답(작업 ID)이 오기 전에 떠나면 응답을 받은 뒤 끊고 멈춘다", async () => {
    let resolve!: (h: { jobId: string; unsubscribe: () => void }) => void;
    generateMock.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const view = await renderAndSubmit();
    view.unmount();
    expect(cancelMock).not.toHaveBeenCalled();
    await act(async () => resolve({ jobId: "j2", unsubscribe }));
    expect(unsubscribe).toHaveBeenCalled();
    expect(cancelMock).toHaveBeenCalledWith("j2");
  });
});

describe("T19.4(화면) 시안 비교 목록은 탭을 오가도 남고, 1안 이상 성공 때만 바뀐다", () => {
  const VARIANT = { design: { v: 1, canvas: { w: 100, h: 100, background: "#FFFFFF" }, elements: [] }, templateId: "t", warnings: [], imageAsText: false };
  const doneWith = (...names: string[]) =>
    ({ type: "done", requested: names.length, provider: CLAUDE, preset: { brand: { logos: [] } }, designs: names.map((templateName) => ({ ...VARIANT, templateName })) }) as unknown as JobEvent;
  const cards = () => screen.getAllByTestId("variant");
  const listed = () => cards().map((c) => within(c).getByText(/^템플릿:/).textContent);
  const pressed = () => cards().map((c) => c.getAttribute("aria-pressed"));
  const edit = () => screen.getByTestId("edit");
  const FIRST = ["템플릿: 봄", "템플릿: 여름"];

  /** 첫 목록(봄·여름)을 만들고 B안을 고른다. 저장소는 앱 전체 하나라 앞 테스트의 목록은 이 결과로 바뀐다. */
  async function firstList() {
    const view = await renderAndSubmit();
    emit(doneWith("봄", "여름"));
    await user.click((await screen.findAllByTestId("variant"))[1]);
    expect(pressed()).toEqual(["false", "true"]);
    return view;
  }

  async function generateAgain() {
    await user.click(go());
    await waitFor(() => expect(generateMock).toHaveBeenCalledTimes(2));
  }

  it("결과 뒤 화면을 내렸다 다시 그려도 목록·선택 그대로, 포커스는 옮기지 않는다", async () => {
    const view = await firstList();
    view.unmount();
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await waitFor(() => expect(listed()).toEqual(FIRST));
    expect(pressed()).toEqual(["false", "true"]);
    expect(edit()).toBeEnabled();
    expect(cards()[0]).not.toHaveFocus();
    expect(generateMock).toHaveBeenCalledTimes(1);
  });

  it("생성 중에는 앞 목록을 보이되 카드 고르기·편집 버튼을 끈다", async () => {
    await firstList();
    await generateAgain();
    expect(screen.getByTestId("progress")).toBeInTheDocument();
    expect(listed()).toEqual(FIRST);
    cards().forEach((c) => expect(c).toBeDisabled());
    expect(edit()).toBeDisabled();
    await user.click(cards()[0]);
    expect(pressed()).toEqual(["false", "true"]);
  });

  it("1안 이상 성공하면 새 목록으로 바뀌고 선택은 처음부터, 포커스는 첫 카드", async () => {
    await firstList();
    await generateAgain();
    emit(doneWith("가을"));
    expect(listed()).toEqual(["템플릿: 가을"]);
    expect(pressed()).toEqual(["false"]);
    expect(edit()).toBeDisabled();
    expect(cards()[0]).toHaveFocus();
  });

  it.each<[string, JobEvent]>([
    ["전부 실패", failed("E_TIMEOUT", { provider: "Claude" })],
    ["취소", { type: "cancelled" }],
  ])("%s 면 앞 목록·선택 그대로, 다시 고를 수 있다", async (_, ev) => {
    await firstList();
    await generateAgain();
    emit(ev);
    expect(listed()).toEqual(FIRST);
    expect(pressed()).toEqual(["false", "true"]);
    expect(edit()).toBeEnabled();
    await user.click(cards()[0]);
    expect(pressed()).toEqual(["true", "false"]);
  });

  it.each<[string, JobEvent, string]>([
    ["취소", { type: "cancelled" }, "취소했습니다"],
    ["0안", { type: "done", requested: 2, provider: CLAUDE, preset: { brand: { logos: [] } }, designs: [] } as unknown as JobEvent, "2개 중 0개를 만들었습니다"],
  ])("앞 목록이 남은 채 %s 로 끝나면 상태 줄이 보인다", async (_, ev, text) => {
    await firstList();
    await generateAgain();
    emit(ev);
    expect(listed()).toEqual(FIRST);
    const state = screen.getByTestId("state");
    expect(state).toHaveTextContent(text);
    expect(state.parentElement).not.toHaveClass("vh");
  });

  it("새 목록이 카드로 보이면 상태 줄은 숨긴다", async () => {
    await firstList();
    expect(screen.getByTestId("state").parentElement).toHaveClass("vh");
  });

  it("화면을 떠난 뒤 늦게 온 done 은 목록을 바꾸지 않는다", async () => {
    const view = await firstList();
    await generateAgain();
    const onEvent = generateMock.mock.lastCall![1];
    view.unmount();
    act(() => onEvent(doneWith("가을")));
    render(<GenerateScreen title="시안 생성" navigate={navigate} />);
    await waitFor(() => expect(listed()).toEqual(FIRST));
  });
});
