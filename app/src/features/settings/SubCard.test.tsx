import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  get: vi.fn(),
  recheck: vi.fn(),
  setOrder: vi.fn(),
  setEnabled: vi.fn(),
  login: vi.fn(),
  loginCancel: vi.fn(),
  loginCode: vi.fn(),
  logout: vi.fn(),
  openLink: vi.fn(),
  setModel: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

type State = NonNullable<settings.ConnRow["state"]>;
type Lamp = NonNullable<settings.ConnRow["lamp"]>;
type OnEvent = (e: settings.LoginEvent) => void;

const SUBS: settings.SubId[] = ["claude", "codex", "agy"];
type Choices = Partial<Record<settings.SubId, settings.ModelChoice>>;
const NO_CHOICE: settings.ModelChoice = { model: null, cliDefault: true, effort: null, models: [], efforts: [] };
const sub = (id: settings.SubId, [state, lamp]: [State, Lamp], choice = NO_CHOICE): settings.ConnRow => ({
  id,
  group: "sub",
  transport: "cli",
  state,
  lamp,
  auto: false,
  direct: state === "connected" || state === "notSubscription",
  keyLast4: null,
  keyLocked: false,
  imageInput: true,
  choice,
});
/** 구독 카드 3장. 덮어쓰지 않은 연결은 연결됨(초록). */
const ov = (over: Partial<Record<settings.SubId, [State, Lamp]>> = {}, order = SUBS, choices: Choices = {}): AiOverview =>
  makeOverview({ order: [...order], conns: SUBS.map((id) => sub(id, over[id] ?? ["connected", "green"], choices[id])) });

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. */
async function open(overview: AiOverview) {
  vi.resetModules();
  const { loadAiOverview } = await import("./index");
  const { AiSection } = await import("./AiSection");
  const { AppError } = await import("../../ipc");
  m.get.mockResolvedValueOnce(overview);
  render(<AiSection />);
  await act(() => loadAiOverview());
  return { AppError };
}

/** 로그인 시작을 붙잡아 둔다: resolve 로 시작 응답, emit 으로 진행·끝 이벤트. */
function holdLogin() {
  const h = { emit: (() => {}) as OnEvent, resolve: (() => {}) as (off: () => void) => void };
  m.login.mockImplementationOnce((_c: string, _s: boolean, on: OnEvent) => {
    h.emit = on;
    return new Promise((r) => (h.resolve = r));
  });
  return h;
}

const card = (id: string) => within(screen.getByTestId(`sub_${id}`));
const acts = (id: string) => [...screen.getByTestId(`acts_${id}`).querySelectorAll("button")].map((b) => b.textContent);
const btn = (id: string, name: string) => card(id).getByRole("button", { name });

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("T12.13 구독 카드 상태 9종", () => {
  it.each<[State, Lamp, string, string[]]>([
    ["checking", "gray", "확인 중…", []],
    ["notInstalled", "gray", "설치되지 않음", ["공식 설치 안내", "다시 확인"]],
    ["loginNeeded", "gray", "로그인 필요", ["로그인"]],
    ["loggingIn", "blue", "로그인하는 중…", []],
    ["connected", "green", "연결됨", ["다른 계정으로 로그인", "로그아웃", "이 앱에서 쓰지 않기"]],
    ["notSubscription", "yellow", "구독이 아닌 방식으로 로그인됨", ["다른 계정으로 로그인"]],
    ["checkFailed", "red", "연결을 확인하지 못했습니다", ["다시 확인"]],
    ["freeBlocked", "red", "무료 계정 사용 불가", ["다른 계정으로 로그인"]],
    ["disabled", "gray", "이 앱에서 쓰지 않음", ["다시 쓰기"]],
  ])("%s → 글자·점 색·버튼", async (state, lamp, text, buttons) => {
    await open(ov({ claude: [state, lamp] }));
    const st = screen.getByTestId("state_claude");
    expect(st).toHaveTextContent(text);
    expect(st.className).toMatch(new RegExp(lamp));
    expect(st).toHaveAttribute("aria-live", "polite");
    expect(acts("claude")).toEqual(buttons);
    // 버튼 이름에 연결 이름이 든다.
    for (const b of buttons) expect(btn("claude", `Claude ${b}`)).toBeInTheDocument();
  });

  it("Antigravity: 로그인·로그아웃 버튼 없이 터미널 안내, 연결됨이면 쓰지 않기만", async () => {
    await open(ov({ agy: ["loginNeeded", "gray"] }));
    expect(acts("agy")).toEqual([]);
    expect(card("agy").getByText("터미널에서 agy 를 실행한 뒤 안내대로 Google 계정으로 로그인하세요")).toBeInTheDocument();
    expect(acts("codex")).toEqual(["다른 계정으로 로그인", "로그아웃", "이 앱에서 쓰지 않기"]);
    cleanup();
    await open(ov());
    expect(acts("agy")).toEqual(["이 앱에서 쓰지 않기"]);
  });

  it("카드는 order 순, 이름·CLI·순번, 끝 카드의 위·아래 비활성, 다시 확인은 절 맨 위", async () => {
    await open(ov({}, ["codex", "claude", "agy"]));
    const ids = [...document.querySelectorAll("[data-testid^=sub_]")].map((el) => el.getAttribute("data-testid"));
    expect(ids).toEqual(["sub_codex", "sub_claude", "sub_agy"]);
    expect(card("codex").getByText("Codex")).toBeInTheDocument();
    expect(card("codex").getByText("Codex CLI")).toBeInTheDocument();
    expect(card("agy").getByText("3")).toBeInTheDocument();
    expect(btn("codex", "Codex 위로")).toBeDisabled();
    expect(btn("agy", "Antigravity 아래로")).toBeDisabled();
    expect(btn("claude", "Claude 위로")).toBeEnabled();
    const recheck = screen.getByTestId("recheck");
    expect(recheck.compareDocumentPosition(screen.getByTestId("sub_codex")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    m.setOrder.mockResolvedValueOnce(ov({}, ["claude", "codex", "agy"]));
    await userEvent.click(btn("claude", "Claude 위로"));
    expect(m.setOrder).toHaveBeenCalledWith(["claude", "codex", "agy"]);
    m.recheck.mockResolvedValueOnce(ov());
    await userEvent.click(recheck);
    expect(m.recheck).toHaveBeenCalledTimes(1);
  });

  it("공식 설치 안내는 누를 때만 펼친다: 설치 명령 한 줄 + 도움 한 줄", async () => {
    const missing: [State, Lamp] = ["notInstalled", "gray"];
    await open(ov({ claude: missing, codex: missing, agy: missing }));
    const lines: [settings.SubId, string, string, string][] = [
      ["claude", "Claude", "Claude Code 를 설치하세요: npm install -g @anthropic-ai/claude-code", "설치가 잘 안 되면 Claude에게 'Claude Code 설치 방법'을 물어보거나 검색해 보세요."],
      ["codex", "Codex", "Codex CLI 를 설치하세요: npm install -g @openai/codex", "설치가 잘 안 되면 ChatGPT에게 'Codex CLI 설치 방법'을 물어보거나 검색해 보세요."],
      ["agy", "Antigravity", "Antigravity CLI 를 설치하세요: https://antigravity.google/cli/install", "설치가 잘 안 되면 Gemini에게 'Antigravity CLI 설치 방법'을 물어보거나 검색해 보세요."],
    ];
    for (const [id, name, install, help] of lines) {
      const guide = btn(id, `${name} 공식 설치 안내`);
      expect(guide).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByText(install)).not.toBeInTheDocument();
      await userEvent.click(guide);
      expect(guide).toHaveAttribute("aria-expanded", "true");
      expect(card(id).getByText(install)).toBeInTheDocument();
      expect(card(id).getByText(help)).toBeInTheDocument();
    }
  });

  it("쓰지 않기 → setEnabled(false), 실패하면 연결됨으로 돌아가고 오류는 그 카드에", async () => {
    const { AppError } = await open(ov());
    m.setEnabled.mockResolvedValueOnce(ov({ claude: ["disabled", "gray"] }));
    await userEvent.click(btn("claude", "Claude 이 앱에서 쓰지 않기"));
    expect(m.setEnabled).toHaveBeenCalledWith("claude", false);
    expect(screen.getByTestId("state_claude")).toHaveTextContent("이 앱에서 쓰지 않음");

    m.setEnabled.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_enabled E_SAVE", { path: "settings.json" }));
    await userEvent.click(btn("claude", "Claude 다시 쓰기"));
    expect(m.setEnabled).toHaveBeenLastCalledWith("claude", true);
    expect(screen.getByTestId("state_claude")).toHaveTextContent("이 앱에서 쓰지 않음");
    expect(card("claude").getByRole("alert")).toHaveTextContent("E_SAVE");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });
});

describe("T12.4 로그인 진행(화면)", () => {
  it("시작 → 진행 표시·취소(시작 중엔 막음)·다른 카드 막음 → 주소 열기·복사 → 코드 넘기기 → 취소", async () => {
    const user = userEvent.setup();
    await open(ov({ claude: ["loginNeeded", "gray"], codex: ["loginNeeded", "gray"] }));
    const h = holdLogin();
    await user.click(btn("claude", "Claude 로그인"));
    expect(m.login).toHaveBeenCalledWith("claude", false, expect.any(Function));
    expect(screen.getByTestId("state_claude")).toHaveTextContent("로그인하는 중…");
    expect(screen.getByTestId("state_claude").className).toMatch(/blue/);
    expect(card("claude").getByText("브라우저에서 로그인을 마치세요")).toBeInTheDocument();
    expect(btn("claude", "Claude 로그인 취소")).toBeDisabled();
    expect(card("claude").queryByLabelText("코드 붙여넣기")).not.toBeInTheDocument();
    // 앱 전체 로그인은 하나: 다른 카드의 로그인·계정 바꾸기·로그아웃이 막힌다.
    expect(btn("codex", "Codex 로그인")).toBeDisabled();
    expect(btn("agy", "Antigravity 이 앱에서 쓰지 않기")).toBeEnabled();

    await act(async () => h.resolve(() => {}));
    act(() => h.emit({ type: "started" }));
    expect(btn("claude", "Claude 로그인 취소")).toBeEnabled();
    expect(card("claude").getByText("브라우저가 열리지 않았나요?")).toBeInTheDocument();
    expect(card("claude").queryByRole("button", { name: "Claude 열기" })).not.toBeInTheDocument();

    act(() => h.emit({ type: "url", url: "https://claude.ai/oauth?x=1" }));
    m.openLink.mockResolvedValueOnce(undefined);
    await user.click(btn("claude", "Claude 열기"));
    expect(m.openLink).toHaveBeenCalledWith("login:claude");
    await user.click(btn("claude", "Claude 복사"));
    expect(await navigator.clipboard.readText()).toBe("https://claude.ai/oauth?x=1");
    expect(card("claude").getByText("주소를 복사했습니다")).toBeInTheDocument();

    const input = card("claude").getByLabelText("코드 붙여넣기");
    const send = btn("claude", "코드 보내기");
    expect(send).toBeDisabled();
    m.loginCode.mockResolvedValueOnce(undefined);
    await user.type(input, " abc123 ");
    await user.click(send);
    expect(m.loginCode).toHaveBeenCalledExactlyOnceWith("claude", "abc123");
    expect(input).toHaveValue("");

    m.loginCancel.mockResolvedValueOnce(undefined);
    await user.click(btn("claude", "Claude 로그인 취소"));
    expect(m.loginCancel).toHaveBeenCalledWith("claude");
    m.get.mockResolvedValueOnce(ov({ claude: ["loginNeeded", "gray"], codex: ["loginNeeded", "gray"] }));
    await act(async () => h.emit({ type: "cancelled" }));
    expect(screen.getByTestId("state_claude")).toHaveTextContent("로그인 필요");
    expect(card("claude").queryByText("브라우저에서 로그인을 마치세요")).not.toBeInTheDocument();
    expect(btn("codex", "Codex 로그인")).toBeEnabled();
  });

  it("코드 넘기기 실패 → 값은 남고 오류는 그 카드에, 칸이 오류를 가리킨다", async () => {
    const { AppError } = await open(ov({ claude: ["loginNeeded", "gray"] }));
    const h = holdLogin();
    await userEvent.click(btn("claude", "Claude 로그인"));
    await act(async () => h.resolve(() => {}));
    act(() => h.emit({ type: "started" }));
    m.loginCode.mockRejectedValueOnce(new AppError("E_FORMAT", "settings_login_code E_FORMAT", { field: "code", example: "abc" }));
    const input = card("claude").getByLabelText("코드 붙여넣기");
    await userEvent.type(input, "bad{Enter}");
    const alert = card("claude").getByRole("alert");
    expect(alert).toHaveTextContent("E_FORMAT");
    expect(input).toHaveValue("bad");
    expect(input).toHaveAttribute("aria-describedby", alert.id);
  });

  it("로그인 명령 실패 → 카드에 로그인하지 못했습니다, 로그인 버튼은 다시 시도 / 마감(timedOut) → 백엔드 상태로", async () => {
    await open(ov({ claude: ["loginNeeded", "gray"] }));
    const h = holdLogin();
    await userEvent.click(btn("claude", "Claude 로그인"));
    await act(async () => h.resolve(() => {}));
    m.get.mockResolvedValueOnce(ov({ claude: ["loginNeeded", "gray"] }));
    const params = { provider: "Claude", card: "L_AI_LOGIN_FAILED" };
    await act(async () => h.emit({ type: "failed", code: "E_LOGIN", message: "settings_login E_LOGIN", params }));
    expect(card("claude").getByRole("alert")).toHaveTextContent("E_LOGIN: 로그인하지 못했습니다");
    expect(acts("claude")).toEqual(["다시 시도"]);

    const h2 = holdLogin();
    await userEvent.click(btn("claude", "Claude 다시 시도"));
    expect(card("claude").queryByRole("alert")).not.toBeInTheDocument();
    await act(async () => h2.resolve(() => {}));
    m.get.mockResolvedValueOnce(ov({ claude: ["loginNeeded", "gray"] }));
    await act(async () => h2.emit({ type: "timedOut" }));
    expect(screen.getByTestId("state_claude")).toHaveTextContent("로그인 필요");
    expect(acts("claude")).toEqual(["로그인"]);
  });
});

describe("T12.15 CLI 로그아웃·다른 계정 확인창", () => {
  it("로그아웃 → 확인창(포커스 취소), 취소면 호출 없음, 확인이면 1번, 실패 문구는 카드에", async () => {
    const { AppError } = await open(ov());
    await userEvent.click(btn("claude", "Claude 로그아웃"));
    const dlg = within(screen.getByRole("dialog", { name: "Claude 로그아웃" }));
    expect(dlg.getByText("이 컴퓨터의 Claude Code CLI 로그인이 풀립니다")).toBeInTheDocument();
    expect(dlg.getByRole("button", { name: "취소" })).toHaveFocus();
    await userEvent.click(dlg.getByRole("button", { name: "취소" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(m.logout).not.toHaveBeenCalled();

    m.logout.mockRejectedValueOnce(new AppError("E_LOGIN", "settings_logout E_LOGIN", { provider: "Claude", card: "L_AI_LOGOUT_FAILED" }));
    await userEvent.click(btn("claude", "Claude 로그아웃"));
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "로그아웃" }));
    expect(m.logout).toHaveBeenCalledExactlyOnceWith("claude");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(card("claude").getByRole("alert")).toHaveTextContent("E_LOGIN: 로그아웃하지 못했습니다. 다시 시도하세요");

    m.logout.mockResolvedValueOnce(ov({ claude: ["loginNeeded", "gray"] }));
    await userEvent.click(btn("claude", "Claude 로그아웃"));
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "로그아웃" }));
    expect(screen.getByTestId("state_claude")).toHaveTextContent("로그인 필요");
    expect(card("claude").queryByRole("alert")).not.toBeInTheDocument();
  });

  it("Esc 는 확인창만 닫는다(설정 창까지 닫지 않음)", async () => {
    await open(ov());
    const outer = vi.fn();
    document.addEventListener("keydown", outer);
    await userEvent.click(btn("codex", "Codex 다른 계정으로 로그인"));
    expect(screen.getByRole("dialog", { name: "Codex 다른 계정으로 로그인" })).toHaveTextContent("이 컴퓨터의 Codex CLI 로그인이 풀립니다");
    await userEvent.keyboard("{Escape}");
    document.removeEventListener("keydown", outer);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(outer).not.toHaveBeenCalled();
    expect(m.login).not.toHaveBeenCalled();
  });

  it.each<[State, Lamp]>([
    ["connected", "green"],
    ["freeBlocked", "red"],
  ])("%s 카드의 다른 계정으로 로그인 → 확인 뒤 switchAccount 로그인", async (state, lamp) => {
    await open(ov({ claude: [state, lamp] }));
    holdLogin();
    await userEvent.click(btn("claude", "Claude 다른 계정으로 로그인"));
    expect(m.login).not.toHaveBeenCalled();
    await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "다른 계정으로 로그인" }));
    expect(m.login).toHaveBeenCalledExactlyOnceWith("claude", true, expect.any(Function));
    expect(screen.getByTestId("state_claude")).toHaveTextContent("로그인하는 중…");
  });
});

describe("T2.9 구독 카드 모델·추론 강도(화면)", () => {
  const CLAUDE: settings.ModelChoice = { model: null, cliDefault: true, effort: "low", models: ["claude-opus-5-5", "claude-sonnet-5-5"], efforts: ["low", "high"] };
  const pick = (id: string, what: "모델" | "추론 강도") => card(id).getByRole("combobox", { name: `${id === "claude" ? "Claude" : "Codex"} ${what}` });

  it("직접 고를 수 있는 카드에만 칸: 모델 null → CLI 기본값, 강도 미지원 → 지원 안 함 비활성", async () => {
    await open(ov({ codex: ["notSubscription", "yellow"], agy: ["loginNeeded", "gray"] }, SUBS, { claude: CLAUDE }));
    expect(pick("claude", "모델")).toHaveDisplayValue("CLI 기본값");
    expect([...pick("claude", "모델").querySelectorAll("option")].map((o) => o.textContent)).toEqual(["CLI 기본값", "claude-opus-5-5", "claude-sonnet-5-5"]);
    expect(pick("claude", "추론 강도")).toHaveDisplayValue("낮음");
    expect(pick("claude", "추론 강도")).toBeEnabled();
    expect(pick("codex", "모델")).toHaveDisplayValue("CLI 기본값");
    expect(pick("codex", "추론 강도")).toHaveDisplayValue("지원 안 함");
    expect(pick("codex", "추론 강도")).toBeDisabled();
    expect(card("agy").queryByRole("combobox")).not.toBeInTheDocument();
  });

  it("바로 저장(CLI 기본값 = null), 실패하면 저장된 값으로 되돌리고 오류는 그 카드에", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(ov({}, SUBS, { claude: CLAUDE }));
    m.setModel.mockResolvedValueOnce(ov({}, SUBS, { claude: { ...CLAUDE, model: "claude-sonnet-5-5" } }));
    await user.selectOptions(pick("claude", "모델"), "claude-sonnet-5-5");
    expect(m.setModel).toHaveBeenCalledExactlyOnceWith("claude", "claude-sonnet-5-5", "low");
    expect(pick("claude", "모델")).toHaveValue("claude-sonnet-5-5");

    m.setModel.mockResolvedValueOnce(ov({}, SUBS, { claude: CLAUDE }));
    await user.selectOptions(pick("claude", "모델"), "CLI 기본값");
    expect(m.setModel).toHaveBeenLastCalledWith("claude", null, "low");
    expect(pick("claude", "모델")).toHaveDisplayValue("CLI 기본값");

    m.setModel.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_model E_SAVE", { path: "settings.json" }));
    await user.selectOptions(pick("claude", "추론 강도"), "high");
    expect(m.setModel).toHaveBeenLastCalledWith("claude", null, "high");
    expect(pick("claude", "추론 강도")).toHaveValue("low");
    const alert = card("claude").getByRole("alert");
    expect(alert).toHaveTextContent("E_SAVE");
    expect(pick("claude", "추론 강도")).toHaveAttribute("aria-describedby", alert.id);
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });
});
