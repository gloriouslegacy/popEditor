import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, asAppError, assets, fonts, jobs, presets, templates, type JobEvent, type ProviderRef } from "../../ipc";
import { GenerateScreen } from "./index";

vi.mock("../../ipc", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../ipc")>();
  return {
    ...actual,
    asAppError: vi.fn(actual.asAppError),
    presets: { list: vi.fn() },
    templates: { list: vi.fn() },
    fonts: { list: vi.fn(), layout: vi.fn() },
    assets: { import: vi.fn(), clearTmp: vi.fn() },
    jobs: { generate: vi.fn(), cancel: vi.fn() },
    log: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
  };
});

const PRESETS: presets.PresetSummary[] = [{ id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" }];
const CLAUDE: ProviderRef = { id: "claude", name: "Claude" };
const GEMINI: ProviderRef = { id: "agy", name: "Gemini/Antigravity" };
const KEY = `${"ab".repeat(32)}.png`;
const user = userEvent.setup({ applyAccept: false });
const navigate = vi.fn();
const unsubscribe = vi.fn();
const generateMock = vi.mocked(jobs.generate);
const cancelMock = vi.mocked(jobs.cancel);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(presets.list).mockResolvedValue(PRESETS);
  vi.mocked(templates.list).mockResolvedValue([]);
  vi.mocked(fonts.list).mockResolvedValue([]);
  vi.mocked(assets.import).mockImplementation(async (f) => ({ key: KEY, name: f.name, mime: "image/png", w: 10, h: 10 }));
  vi.mocked(assets.clearTmp).mockResolvedValue(null);
  generateMock.mockResolvedValue({ jobId: "j1", unsubscribe });
  cancelMock.mockResolvedValue(null);
});

const go = () => screen.getByRole("button", { name: "시안 만들기" });
/** 가짜 Channel: 마지막 generate 호출의 onEvent 로 이벤트를 보낸다. */
const emit = (ev: JobEvent) => act(() => generateMock.mock.lastCall![1](ev));
const sent = () => generateMock.mock.lastCall![0];
const failed = (code: string, params: Record<string, string>, retryOther: ProviderRef | null = null, retryKey = false): JobEvent => ({
  type: "failed",
  error: { code, message: `jobs_generate ${code}`, params },
  retryOther,
  retryKey,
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

describe("T6.1(화면) 원인별 코드·메시지", () => {
  const RETRY = ["다시 시도"];
  const RETRY_SETTINGS = ["다시 시도", "설정 열기"];
  it.each([
    ["E_CLI_MISSING", {}, "Claude CLI 가 설치돼 있지 않습니다. 설정에서 설치 안내를 확인하세요", RETRY_SETTINGS],
    ["E_LOGIN", {}, "Claude 로그인이 필요합니다. 터미널에서 로그인한 뒤 다시 시도하세요", RETRY],
    ["E_LIMIT", {}, "Claude 사용 한도에 도달했습니다(무료 계정 한도 포함)", RETRY],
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

  it.each(["E_CLI_MISSING", "E_KEY", "E_KEY_READ"])("설정을 가리키는 %s → 설정 열기를 누르면 설정 화면", async (code) => {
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
  it("대상이 없으면 버튼을 숨긴다", async () => {
    const panel = await failWith(failed("E_LIMIT", { provider: "Claude" }, null));
    expect(within(panel).queryByRole("button", { name: /다른 제공자로 재시도/ })).toBeNull();
  });

  it("대상이 있으면 이름과 함께 보이고, 누르면 그 제공자로 같은 요청(API 키 방식 아님)", async () => {
    const panel = await failWith(failed("E_LIMIT", { provider: "Claude" }, GEMINI));
    expect(buttonsIn(panel)).toEqual(["다시 시도", "다른 제공자로 재시도 (Gemini/Antigravity)"]);
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: "다른 제공자로 재시도 (Gemini/Antigravity)" }));
    expect(generateMock).toHaveBeenCalledTimes(2);
    expect(sent()).toEqual({ ...first, provider: "agy" });
    expect(sent().authOverride).toBeUndefined();
    expect(screen.getByTestId("progress")).toBeInTheDocument();
  });
});

describe("T6.6(화면) API 키로 재시도 표시 조건", () => {
  it("retryKey 가 false 면 숨긴다", async () => {
    const panel = await failWith(failed("E_LOGIN", { provider: "Claude" }, null, false));
    expect(within(panel).queryByRole("button", { name: "API 키로 재시도" })).toBeNull();
  });

  it("retryKey 가 true 면 보이고, 누르면 실패한 제공자를 그 요청만 API 키로", async () => {
    const panel = await failWith(failed("E_LOGIN", { provider: "Claude" }, GEMINI, true));
    expect(buttonsIn(panel)).toEqual(["다시 시도", "다른 제공자로 재시도 (Gemini/Antigravity)", "API 키로 재시도"]);
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: "API 키로 재시도" }));
    expect(sent()).toEqual({ ...first, provider: "claude", authOverride: "apiKey" });
  });

  it("다시 시도는 같은 요청을 그대로 보낸다", async () => {
    const panel = await failWith(failed("E_TIMEOUT", { provider: "Claude" }));
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: "다시 시도" }));
    expect(sent()).toEqual(first);
  });

  it("API 키로 재시도가 실패한 뒤 다시 시도는 방금 요청을 API 키 일회 전환 없이 보낸다", async () => {
    const panel = await failWith(failed("E_LOGIN", { provider: "Claude" }, null, true));
    const first = sent();
    await user.click(within(panel).getByRole("button", { name: "API 키로 재시도" }));
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    emit(failed("E_KEY", { provider: "Claude" }));
    await user.click(within(failPanel()).getByRole("button", { name: "다시 시도" }));
    expect(generateMock).toHaveBeenCalledTimes(3);
    expect(sent()).toEqual({ ...first, provider: "claude" });
    expect(sent().authOverride).toBeUndefined();
  });
});

describe("진행·실패 전환 때 포커스", () => {
  it("진행이 시작되면 취소로, 취소되면 시안 만들기로", async () => {
    await renderAndSubmit();
    const cancel = within(screen.getByTestId("progress")).getByRole("button", { name: "취소" });
    await waitFor(() => expect(cancel).toHaveFocus());
    await user.click(cancel);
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
    await waitFor(() => expect(within(screen.getByTestId("progress")).getByRole("button", { name: "취소" })).toHaveFocus());
    emit({ type: "done", requested: 1, provider: CLAUDE, preset: {}, designs: [] } as unknown as JobEvent);
    expect(go()).toHaveFocus();
  });
});

describe("T6.7(화면) 진행·취소·입력 보존", () => {
  it("진행 중에는 만들기 버튼과 폼을 잠그고 제공자·경과·재요청을 보인다", async () => {
    await renderAndSubmit();
    expect(go()).toBeDisabled();
    expect(screen.getByLabelText("프롬프트")).toBeDisabled();
    expect(screen.getByTestId("state")).toHaveTextContent("시안을 만들고 있습니다.");
    const progress = screen.getByTestId("progress");
    emit({ type: "started", jobId: "j1", provider: CLAUDE, stepped: false });
    expect(progress).toHaveTextContent("시안을 만드는 중");
    expect(progress).toHaveTextContent("Claude");
    expect(progress).toHaveTextContent("0초");
    emit({ type: "retrying", reason: "badResponse" });
    expect(progress).toHaveTextContent("응답을 시안으로 바꾸지 못해 한 번 더 요청하고 있습니다.");
    await user.click(go());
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
    expect(sent()).toMatchObject({ prompt: "봄 세일 30%", count: 2, attachments: [KEY], provider: "auto" });
    const cancel = within(screen.getByTestId("progress")).getByRole("button", { name: "취소" });
    await waitFor(() => expect(cancel).toBeEnabled());
    await user.click(cancel);
    expect(cancelMock).toHaveBeenCalledWith("j1");
    expect(cancel).toBeDisabled();
    emit({ type: "cancelled" });
    expect(screen.queryByTestId("progress")).toBeNull();
    expect(unsubscribe).toHaveBeenCalled();
    expect(screen.getByLabelText("프롬프트")).toHaveValue("봄 세일 30%");
    expect(within(screen.getByTestId("attachments")).getByText("상품.png")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "2" })).toHaveAttribute("aria-pressed", "true");
    expect(go()).toBeEnabled();
    expect(assets.clearTmp).not.toHaveBeenCalled();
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
    const cancel = within(progress).getByRole("button", { name: "취소" });
    await waitFor(() => expect(cancel).toBeEnabled());
    await user.click(cancel);
    await waitFor(() => expect(within(progress).getByRole("alert")).toHaveTextContent("E_IPC: 내부 오류가 발생했습니다 (jobs_cancel)"));
    expect(cancel).toBeEnabled();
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

  it("진행 중 화면을 떠나면 구독을 끊고 작업을 멈춘다, 늦게 온 이벤트는 무시", async () => {
    const view = await renderAndSubmit();
    await waitFor(() => expect(within(screen.getByTestId("progress")).getByRole("button", { name: "취소" })).toBeEnabled());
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
