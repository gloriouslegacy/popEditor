import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, ProviderRowDto } from "../../ipc";
import { format } from "../../ui/messages";

// 같은 모의 함수를 resetModules 뒤에도 쓰도록 hoisted 로 만든다.
const m = vi.hoisted(() => ({
  get: vi.fn(),
  recheck: vi.fn(),
  setOrder: vi.fn(),
  saveKey: vi.fn(),
  removeKey: vi.fn(),
  unlockKeys: vi.fn(),
  setModel: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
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

// claude 카탈로그(모델 3개·강도 5단계), 저장값 Sonnet·높음.
const CLAUDE_CHOICE: ProviderRowDto["choice"] = {
  model: "claude-sonnet-5-5",
  effort: "high",
  models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
  efforts: ["low", "medium", "high", "xhigh", "max"],
};

// 명세 F2 예시: Claude 만료·Codex 미설치·Gemini 로그인됨(무료) → 점 빨강·회색·초록.
const EXAMPLE: AiOverview = {
  rows: [
    row("claude", "Claude", { login: "expired", plan: "unknown", unusableReason: "expired", dot: "red", choice: CLAUDE_CHOICE }),
    row("codex", "ChatGPT/Codex", { installed: false, login: "loggedOut", plan: "unknown", unusableReason: "notInstalled", dot: "gray" }),
    row("agy", "Gemini/Antigravity", { plan: "free", imageInput: false, keySupported: false }),
  ],
  order: ["claude", "codex", "agy"],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  badge: "provider",
  defaultProvider: "agy",
  conns: [],
  modelsFailed: [],
};

const NONE_INSTALLED: AiOverview = {
  ...EXAMPLE,
  rows: EXAMPLE.rows.map((r) => ({ ...r, installed: false, login: "loggedOut", unusableReason: "notInstalled", dot: "gray" })),
  badge: "none",
  defaultProvider: null,
};

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. AppError 도 같은 모듈 그래프에서 꺼낸다. */
async function open(overview: AiOverview | null, onClose = vi.fn()) {
  vi.resetModules();
  const { SettingsDialog, loadAiOverview } = await import("./index");
  const { AppError } = await import("../../ipc");
  if (overview) m.get.mockResolvedValueOnce(overview);
  else m.get.mockReturnValueOnce(new Promise(() => {}));
  const { rerender } = render(<SettingsDialog open onClose={onClose} />);
  await act(async () => {
    if (overview) await loadAiOverview();
    else void loadAiOverview();
  });
  const reopen = (isOpen: boolean) => rerender(<SettingsDialog open={isOpen} onClose={onClose} />);
  return { AppError, onClose, reopen };
}

/** 표의 행 순서대로 제공자 이름(펼침 칸 행에는 이름이 없다). */
const names = () => [...screen.getByTestId("provRows").querySelectorAll("b")].map((b) => b.textContent);
const rowOf = (name: string) => screen.getByText(name).closest("tr") as HTMLElement;
/** 그 행 아래 펼침 칸(바로 아래는 모델·추론 강도 줄). */
const moreOf = (name: string) => rowOf(name).nextElementSibling?.nextElementSibling as HTMLElement;
const patch = (id: string, over: Partial<ProviderRowDto>): AiOverview => ({
  ...EXAMPLE,
  rows: EXAMPLE.rows.map((r) => (r.id === id ? { ...r, ...over } : r)),
});

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("SettingsDialog 표시", () => {
  it("명세 예시 → 3행 문구·점 클래스·설치 안내(T2.1)", async () => {
    await open(EXAMPLE);
    expect(screen.getByRole("heading", { name: format("L_AI_TITLE") })).toBeInTheDocument();
    expect(screen.getByText("이 컴퓨터에 설치된 AI CLI를 실행합니다.")).toBeInTheDocument();
    expect(screen.getByText("무료 계정 사용 여부와 한도는 제공자마다 다릅니다.")).toBeInTheDocument();
    expect(screen.getByText("키는 이 컴퓨터의 암호 저장소에 저장됩니다.")).toBeInTheDocument();
    for (const h of ["PICK", "AUTO", "FAIL"]) expect(screen.getByText(format(`L_AI_HINT_${h}`))).toBeInTheDocument();
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(
      ["ORDER", "PROVIDER", "INSTALL", "LOGIN", "PLAN", "IMAGE", "KEY"].map((c) => format(`L_AI_COL_${c}`)),
    );
    expect(names()).toEqual(["Claude", "ChatGPT/Codex", "Gemini/Antigravity"]);

    const claude = within(rowOf("Claude"));
    expect(claude.getByText("로그인 만료")).toBeInTheDocument();
    expect(claude.getByText("만료")).toBeInTheDocument();
    expect(claude.getByText("설치됨")).toBeInTheDocument();
    // 점 옆 상태 글자와 설치 칸
    expect(within(rowOf("ChatGPT/Codex")).getAllByText("미설치")).toHaveLength(2);
    expect(moreOf("ChatGPT/Codex")).toHaveTextContent(format("L_AI_GUIDE_INSTALL_CODEX"));
    const agy = within(rowOf("Gemini/Antigravity"));
    expect(agy.getByText("사용 가능")).toBeInTheDocument();
    expect(agy.getByText("무료")).toBeInTheDocument();
    expect(agy.getByText("텍스트로 대체")).toBeInTheDocument();
    expect(screen.queryByText(format("L_AI_GUIDE_INSTALL_CLAUDE"))).not.toBeInTheDocument();
    expect(screen.queryByText(format("L_AI_GUIDE_INSTALL_HELP_CLAUDE"))).not.toBeInTheDocument();
    expect(screen.queryByText(format("L_AI_GUIDE_INSTALL_HELP_AGY"))).not.toBeInTheDocument();

    expect(screen.getByTestId("dot_claude").className).toMatch(/red/);
    expect(screen.getByTestId("dot_codex").className).toMatch(/gray/);
    expect(screen.getByTestId("dot_agy").className).toMatch(/green/);
  });

  it("셋 다 미설치 → 각 행에 설치 안내(T2.5)", async () => {
    await open(NONE_INSTALLED);
    for (const id of ["CLAUDE", "CODEX", "AGY"]) {
      // 설치 명령 줄 바로 다음 줄이 제공사 AI 질문·검색 유도
      const install = screen.getByText(format(`L_AI_GUIDE_INSTALL_${id}`));
      expect(install.nextElementSibling).toHaveTextContent(format(`L_AI_GUIDE_INSTALL_HELP_${id}`));
    }
    expect(screen.getByText(format("L_AI_GUIDE_INSTALL_HELP_AGY"))).toHaveTextContent(
      "설치가 잘 안 되면 Gemini에게 'Antigravity CLI 설치 방법'을 물어보거나 검색해 보세요.",
    );
    // 행마다 점 옆 상태 글자와 설치 칸
    expect(screen.getAllByText("미설치")).toHaveLength(6);
  });

  it("키 있는 행은 끝 4자리만 보인다", async () => {
    await open(patch("codex", { keyLast4: "7f3a" }));
    expect(within(rowOf("ChatGPT/Codex")).getByText("••••7f3a")).toBeInTheDocument();
  });

  it("키 방식 미지원(agy)은 키 등록 대신 안내 문구", async () => {
    await open(EXAMPLE);
    expect(screen.queryByTestId("keyAdd_agy")).not.toBeInTheDocument();
    expect(within(rowOf("Gemini/Antigravity")).getByText(format("L_AI_KEY_UNSUPPORTED"))).toBeInTheDocument();
  });

  it("로그인 안내는 누를 때만 그 행 아래에 펼친다", async () => {
    await open(EXAMPLE);
    const guide = within(rowOf("Claude")).getByRole("button", { name: "로그인 안내" });
    expect(screen.queryByText(format("L_AI_GUIDE_LOGIN_CLAUDE"))).not.toBeInTheDocument();
    await userEvent.click(guide);
    expect(moreOf("Claude")).toHaveTextContent(format("L_AI_GUIDE_LOGIN_CLAUDE"));
  });

  it("상태를 받기 전 → 확인 중, busy 동안 다시 확인 비활성", async () => {
    await open(null);
    expect(screen.getByRole("status")).toHaveTextContent("확인 중");
    expect(screen.getByTestId("recheck")).toBeDisabled();
    expect(screen.getByTestId("close")).toBeEnabled();
  });

  it("끝 행의 위·아래 버튼은 비활성", async () => {
    await open(EXAMPLE);
    expect(within(rowOf("Claude")).getByRole("button", { name: "위로" })).toBeDisabled();
    expect(within(rowOf("Gemini/Antigravity")).getByRole("button", { name: "아래로" })).toBeDisabled();
    expect(within(rowOf("Claude")).getByRole("button", { name: "아래로" })).toBeEnabled();
  });
});

describe("SettingsDialog 조작", () => {
  it("set_order E_SAVE → 순서 원복 + 오류 문구", async () => {
    const { AppError } = await open(EXAMPLE);
    m.setOrder.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_order E_SAVE", { path: "settings.json" }));
    await userEvent.click(within(rowOf("Claude")).getByRole("button", { name: "아래로" }));
    expect(m.setOrder).toHaveBeenCalledWith(["codex", "claude", "agy"]);
    expect(names()).toEqual(["Claude", "ChatGPT/Codex", "Gemini/Antigravity"]);
    expect(screen.getByRole("alert")).toHaveTextContent(`E_SAVE: ${format("E_SAVE", { path: "settings.json" })}`);
  });

  it("API 키 등록 → 그 행 아래 입력칸에 포커스, 취소 → 접히고 버튼으로, 다시 펼치면 빈 칸", async () => {
    await open(EXAMPLE);
    expect(screen.queryByTestId("key_claude")).not.toBeInTheDocument();
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    expect(within(moreOf("Claude")).getByLabelText("Claude API 키")).toHaveFocus();
    await userEvent.keyboard("sk-abcd");
    await userEvent.click(screen.getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("key_claude")).not.toBeInTheDocument();
    expect(screen.getByTestId("keyAdd_claude")).toHaveFocus();
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    expect(screen.getByTestId("key_claude")).toHaveValue("");
    expect(m.saveKey).not.toHaveBeenCalled();
  });

  it("키에 공백 → 즉시 오류, 저장 비활성, ipc 미호출", async () => {
    await open(EXAMPLE);
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    await userEvent.type(screen.getByTestId("key_claude"), "ab cd{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("E_FORMAT");
    const save = screen.getByRole("button", { name: "저장" });
    expect(save).toBeDisabled();
    await userEvent.click(save);
    expect(m.saveKey).not.toHaveBeenCalled();
  });

  it("저장 성공 → 끝 4자리 표시, 입력은 비워진다(옛 claude 행 키는 anthropic 연결로)", async () => {
    await open(EXAMPLE);
    m.saveKey.mockResolvedValueOnce(patch("claude", { keyLast4: "1234" }));
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    await userEvent.type(screen.getByTestId("key_claude"), "sk-abcd1234");
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    expect(m.saveKey).toHaveBeenCalledWith("anthropic", "sk-abcd1234");
    expect(screen.getByText("••••1234")).toBeInTheDocument();
    expect(screen.queryByTestId("key_claude")).not.toBeInTheDocument();

    // 키 삭제 뒤 다시 펼친 입력 칸이 비어 있어야 원문이 state 에 남지 않은 것이다.
    m.removeKey.mockResolvedValueOnce(EXAMPLE);
    await userEvent.click(screen.getByTestId("keyDel_claude"));
    await userEvent.click(screen.getByTestId("keyDelYes_claude"));
    expect(m.removeKey).toHaveBeenCalledWith("anthropic");
    expect(screen.queryByTestId("key_claude")).not.toBeInTheDocument();
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    expect(screen.getByTestId("key_claude")).toHaveValue("");
  });

  it("옛 codex 행 키 저장·삭제는 openai 연결로", async () => {
    await open(EXAMPLE);
    m.saveKey.mockResolvedValueOnce(patch("codex", { keyLast4: "5678" }));
    await userEvent.click(screen.getByTestId("keyAdd_codex"));
    await userEvent.type(screen.getByTestId("key_codex"), "sk-efgh5678");
    await userEvent.click(screen.getByRole("button", { name: "저장" }));
    expect(m.saveKey).toHaveBeenCalledWith("openai", "sk-efgh5678");
    expect(screen.getByText("••••5678")).toBeInTheDocument();

    m.removeKey.mockResolvedValueOnce(EXAMPLE);
    await userEvent.click(screen.getByTestId("keyDel_codex"));
    await userEvent.click(screen.getByTestId("keyDelYes_codex"));
    expect(m.removeKey).toHaveBeenCalledWith("openai");
  });

  it("키 삭제 → 확인만 열리고 포커스는 취소, 취소하면 그대로, 삭제하면 1번 호출", async () => {
    await open(patch("claude", { keyLast4: "1234" }));
    await userEvent.click(screen.getByTestId("keyDel_claude"));
    const ask = within(within(moreOf("Claude")).getByRole("group", { name: "Claude API 키를 삭제할까요?" }));
    expect(ask.getByRole("button", { name: "취소" })).toHaveFocus();
    expect(m.removeKey).not.toHaveBeenCalled();

    await userEvent.click(ask.getByRole("button", { name: "취소" }));
    expect(screen.queryByRole("group")).not.toBeInTheDocument();
    expect(screen.getByTestId("keyDel_claude")).toHaveFocus();
    expect(screen.getByText("••••1234")).toBeInTheDocument();
    expect(m.removeKey).not.toHaveBeenCalled();

    let done!: (v: AiOverview) => void;
    m.removeKey.mockReturnValueOnce(new Promise((r) => (done = r)));
    await userEvent.click(screen.getByTestId("keyDel_claude"));
    await userEvent.dblClick(screen.getByTestId("keyDelYes_claude"));
    expect(screen.getByTestId("keyDelYes_claude")).toBeDisabled();
    await act(async () => done(EXAMPLE));
    expect(m.removeKey).toHaveBeenCalledTimes(1);
    expect(m.removeKey).toHaveBeenCalledWith("anthropic");
    expect(screen.queryByRole("group")).not.toBeInTheDocument();
    expect(screen.getByTestId("keyAdd_claude")).toHaveFocus();
  });

  it("저장 실패 E_KEYSTORE → 입력칸 아래에만 오류, 값은 남고 고쳐 쓰면 오류가 사라진다", async () => {
    const { AppError } = await open(EXAMPLE);
    m.saveKey.mockRejectedValueOnce(new AppError("E_KEYSTORE", "settings_save_key E_KEYSTORE"));
    await userEvent.click(screen.getByTestId("keyAdd_claude"));
    const input = screen.getByTestId("key_claude");
    expect(input).not.toHaveAttribute("aria-describedby");
    await userEvent.type(input, "sk-abcd1234{Enter}");
    const alert = within(moreOf("Claude")).getByRole("alert");
    expect(alert).toHaveTextContent("E_KEYSTORE");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(input).toHaveAttribute("aria-describedby", alert.id);
    expect(input).toHaveValue("sk-abcd1234");

    await userEvent.type(input, "5");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(input).not.toHaveAttribute("aria-describedby");
  });

  it("Tab·Shift+Tab 은 창 안에서만 돈다(비활성 요소 제외)", async () => {
    render(<button>창 밖</button>);
    await open(EXAMPLE);
    const dialog = screen.getByTestId("settings");
    // Claude 행의 위로 버튼은 비활성이라 첫 요소는 아래로 버튼이다.
    const first = within(rowOf("Claude")).getByRole("button", { name: "아래로" });
    const last = screen.getByTestId("close");

    expect(dialog).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(last).toHaveFocus();
    await userEvent.tab();
    expect(first).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(last).toHaveFocus();

    act(() => dialog.focus());
    await userEvent.tab();
    expect(first).toHaveFocus();
    // 가운데에서는 다음 요소로 그대로 간다.
    await userEvent.tab();
    expect(within(rowOf("Claude")).getByRole("button", { name: "로그인 안내" })).toHaveFocus();

    // 누른 버튼이 비활성이 되어 포커스가 창 밖으로 빠져도 Tab 이면 돌아온다.
    act(() => (document.activeElement as HTMLElement).blur());
    await userEvent.tab();
    expect(first).toHaveFocus();
  });

  it("잠김 → 저장·삭제 막힘, 풀기 거절이면 그대로, 풀리면 정상(T2.8)", async () => {
    const locked = patch("claude", { keyLocked: true });
    await open(locked);
    const claude = within(rowOf("Claude"));
    const expectLocked = () => {
      expect(claude.getByText("잠김")).toBeInTheDocument();
      expect(screen.queryByTestId("keyDel_claude")).not.toBeInTheDocument();
      expect(screen.queryByTestId("keyAdd_claude")).not.toBeInTheDocument();
      // 저장한 키가 없는 다른 행도 잠긴 동안 저장할 수 없다.
      expect(screen.getByTestId("keyAdd_codex")).toBeDisabled();
    };
    expectLocked();
    expect(m.unlockKeys).not.toHaveBeenCalled();

    let refuse!: (v: AiOverview) => void;
    m.unlockKeys.mockReturnValueOnce(new Promise((r) => (refuse = r)));
    await userEvent.click(screen.getByTestId("unlock_claude"));
    expect(screen.getByTestId("unlock_claude")).toBeDisabled();
    await act(async () => refuse(locked));
    expectLocked();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByTestId("unlock_claude")).toBeEnabled();

    m.unlockKeys.mockResolvedValueOnce(patch("claude", { keyLast4: "10cd", unusableReason: null, dot: "green" }));
    await userEvent.click(screen.getByTestId("unlock_claude"));
    expect(m.unlockKeys).toHaveBeenCalledTimes(2);
    expect(claude.getByText("••••10cd")).toBeInTheDocument();
    expect(claude.getByText("사용 가능")).toBeInTheDocument();
    expect(screen.getByTestId("keyDel_claude")).toBeEnabled();
    expect(screen.getByTestId("keyAdd_codex")).toBeEnabled();
  });

  it.each(["닫기", "Esc"])("열면 포커스가 창 안으로, %s 로 닫으면 연 버튼으로", async (how) => {
    const { SettingsDialog } = await import("./index");
    function Host() {
      const [isOpen, setOpen] = useState(false);
      return (
        <>
          <button onClick={() => setOpen(true)}>열기</button>
          <SettingsDialog open={isOpen} onClose={() => setOpen(false)} />
        </>
      );
    }
    render(<Host />);
    const opener = screen.getByRole("button", { name: "열기" });
    await userEvent.click(opener);
    expect(screen.getByTestId("settings")).toContainElement(document.activeElement as HTMLElement);
    if (how === "Esc") await userEvent.keyboard("{Escape}");
    else await userEvent.click(screen.getByTestId("close"));
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it("오류 뒤 닫았다 다시 열면 지난 오류가 보이지 않는다", async () => {
    const { AppError, reopen } = await open(EXAMPLE);
    m.setOrder.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_order E_SAVE", { path: "settings.json" }));
    await userEvent.click(within(rowOf("Claude")).getByRole("button", { name: "아래로" }));
    expect(screen.getByRole("alert")).toHaveTextContent("E_SAVE");

    reopen(false);
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    reopen(true);
    expect(screen.getByTestId("settings")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("모델·강도 현재 값과 목록, 강도 미지원 행은 지원 안 함으로 비활성(T2.9)", async () => {
    await open(EXAMPLE);
    const opts = (id: string) => [...(screen.getByTestId(id) as HTMLSelectElement).options].map((o) => [o.value, o.text]);
    expect(screen.getByTestId("model_claude")).toHaveValue("claude-sonnet-5-5");
    expect(opts("model_claude")).toEqual([["", "CLI 기본값"], ...CLAUDE_CHOICE.models.map((m) => [m, m])]);
    expect(screen.getByTestId("effort_claude")).toHaveValue("high");
    expect(screen.getByTestId("effort_claude")).toBeEnabled();
    expect(opts("effort_claude").map(([, t]) => t)).toEqual(["낮음", "보통", "높음", "매우 높음", "최대"]);
    expect(screen.getByLabelText("모델", { selector: "[data-testid=model_claude]" })).toBeInTheDocument();
    expect(screen.getByLabelText("추론 강도", { selector: "[data-testid=effort_claude]" })).toBeInTheDocument();

    expect(screen.getByTestId("model_codex")).toHaveValue("");
    expect(opts("model_codex")).toEqual([["", "CLI 기본값"]]);
    expect(screen.getByTestId("effort_codex")).toBeDisabled();
    expect(screen.getByTestId("effort_codex")).toHaveDisplayValue("지원 안 함");
  });

  it("모델·강도를 바꾸면 settings.setModel 로 둘 다 보내고 응답으로 갱신, 저장 중엔 비활성(T2.9)", async () => {
    await open(EXAMPLE);
    const saved = (over: Partial<ProviderRowDto["choice"]>) => patch("claude", { choice: { ...CLAUDE_CHOICE, ...over } });
    let done!: (v: AiOverview) => void;
    m.setModel.mockReturnValueOnce(new Promise((r) => (done = r)));
    await userEvent.selectOptions(screen.getByTestId("model_claude"), "CLI 기본값");
    expect(m.setModel).toHaveBeenCalledExactlyOnceWith("claude", null, "high");
    expect(screen.getByTestId("model_claude")).toBeDisabled();
    expect(screen.getByTestId("effort_claude")).toBeDisabled();
    await act(async () => done(saved({ model: null })));
    expect(screen.getByTestId("model_claude")).toHaveValue("");

    m.setModel.mockResolvedValueOnce(saved({ model: null, effort: "max" }));
    await userEvent.selectOptions(screen.getByTestId("effort_claude"), "최대");
    expect(m.setModel).toHaveBeenLastCalledWith("claude", null, "max");
    expect(screen.getByTestId("effort_claude")).toHaveValue("max");

    m.setModel.mockResolvedValueOnce(saved({ model: "claude-opus-5-5", effort: "max" }));
    await userEvent.selectOptions(screen.getByTestId("model_claude"), "claude-opus-5-5");
    expect(m.setModel).toHaveBeenLastCalledWith("claude", "claude-opus-5-5", "max");
    expect(screen.getByTestId("model_claude")).toHaveValue("claude-opus-5-5");
    expect(m.setModel).toHaveBeenCalledTimes(3);
  });

  it.each(["E_SAVE", "E_FORMAT"])("모델·강도 저장 실패 %s → 저장된 값으로 원복, 오류는 그 행에만(T2.9)", async (code) => {
    const { AppError } = await open(EXAMPLE);
    m.setModel.mockRejectedValueOnce(new AppError(code, `settings_set_model ${code}`, { path: "settings.json", field: "effort", example: "low" }));
    await userEvent.selectOptions(screen.getByTestId("effort_claude"), "최대");
    expect(m.setModel).toHaveBeenCalledWith("claude", "claude-sonnet-5-5", "max");
    expect(screen.getByTestId("effort_claude")).toHaveValue("high");
    expect(screen.getByTestId("model_claude")).toHaveValue("claude-sonnet-5-5");
    const line = screen.getByTestId("effort_claude").closest("tr") as HTMLElement;
    const alert = within(line).getByRole("alert");
    expect(alert).toHaveTextContent(code);
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(screen.getByTestId("effort_claude")).toHaveAttribute("aria-describedby", alert.id);

    m.setModel.mockResolvedValueOnce(patch("claude", { choice: { ...CLAUDE_CHOICE, effort: "low" } }));
    await userEvent.selectOptions(screen.getByTestId("effort_claude"), "낮음");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByTestId("effort_claude")).toHaveValue("low");
  });

  it("닫기 버튼·Esc → onClose, open=false 면 그리지 않는다", async () => {
    const { onClose } = await open(EXAMPLE);
    await userEvent.click(screen.getByTestId("close"));
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(2);

    const { SettingsDialog } = await import("./index");
    const { container } = render(<SettingsDialog open={false} onClose={onClose} />);
    expect(container).toBeEmptyDOMElement();
  });
});
