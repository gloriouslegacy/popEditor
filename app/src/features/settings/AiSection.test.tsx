import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, settings } from "../../ipc";
import { CLAUDE_CHOICE, makeOverview } from "../../ipc/overview.testkit";
import { format } from "../../ui/messages";

// 같은 모의 함수를 resetModules 뒤에도 쓰도록 hoisted 로 만든다.
const m = vi.hoisted(() => ({
  get: vi.fn(),
  recheck: vi.fn(),
  saveKey: vi.fn(),
  removeKey: vi.fn(),
  setModel: vi.fn(),
  refreshModels: vi.fn(),
  setDefault: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

type Conn = settings.ConnRow;
const SUBS: settings.ConnId[] = ["claude", "codex", "agy"];
const OTHERS: settings.ConnId[] = ["anthropic", "openai", "google", "openrouter"];

/** 구독은 연결됨, 키·OpenRouter 는 키 없음. */
const conn = (id: settings.ConnId, over: Partial<Conn> = {}): Conn => {
  const sub = SUBS.includes(id);
  return {
    id,
    group: sub ? "sub" : id === "openrouter" ? "free" : "key",
    transport: sub ? "cli" : "http",
    state: sub ? "connected" : null,
    lamp: sub ? "green" : null,
    direct: sub,
    keyLast4: null,
    keyLocked: false,
    imageInput: true,
    choice: { model: null, cliDefault: true, effort: "low", models: [`${id}-1`, `${id}-2`], efforts: ["low", "high"] },
    ...over,
  };
};
/** 연결 7개(구독 3·키 3·OpenRouter). */
const ov = (over: Partial<Record<settings.ConnId, Partial<Conn>>> = {}, extra: Partial<AiOverview> = {}): AiOverview =>
  makeOverview({ conns: [...SUBS, ...OTHERS].map((id) => conn(id, over[id])), ...extra });

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. AppError 도 같은 모듈 그래프에서 꺼낸다. */
async function open(overview: AiOverview | null) {
  vi.resetModules();
  const { loadAiOverview } = await import("./index");
  const { AiSection } = await import("./AiSection");
  const { AppError } = await import("../../ipc");
  if (overview) m.get.mockResolvedValueOnce(overview);
  else m.get.mockReturnValueOnce(new Promise(() => {}));
  render(<AiSection />);
  await act(async () => {
    if (overview) await loadAiOverview();
    else void loadAiOverview();
  });
  return { AppError };
}

const ids = (selector: string) => [...document.querySelectorAll(selector)].map((el) => el.getAttribute("data-testid"));
const keyCard = (id: string) => within(screen.getByTestId(`keyCard_${id}`));
const groupOf = (el: HTMLElement) => within(el.closest("section") as HTMLElement);

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("AiSection 묶음(F12)", () => {
  // 사용량 묶음은 usageStore 의 prefs 가 있어야 보여 여기서는 그리지 않는다(UsageSettings.test 몫).
  it("소개 → 구독 카드(order 순) → API 키 3장 → OpenRouter, 옛 표 없음", async () => {
    await open(ov({}, { order: ["codex", "claude", "agy"] }));
    expect(screen.getByText("구독 계정으로 연결하거나 API 키를 등록합니다.")).toBeInTheDocument();
    expect(screen.getByText("무료 계정 사용 여부와 한도는 제공자마다 다릅니다.")).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["구독으로 연결", "API 키", "무료로 써 보기 (OpenRouter)"]);
    expect(ids("[data-testid^=sub_]")).toEqual(["sub_codex", "sub_claude", "sub_agy"]);
    expect(ids("[data-testid^=keyCard_], [data-testid=freeCard]")).toEqual(["keyCard_anthropic", "keyCard_openai", "keyCard_google", "freeCard"]);
    const keys = groupOf(screen.getByTestId("keyCard_anthropic"));
    expect(keys.getByText(format("L_AI_KEY_INTRO"))).toBeInTheDocument();
    expect(keys.getByText("키는 이 컴퓨터의 암호 저장소에 저장됩니다.")).toBeInTheDocument();
    expect(groupOf(screen.getByTestId("freeCard")).getByText(format("L_AI_FREE_INTRO"))).toBeInTheDocument();
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
    // 키는 API 키 묶음에서만 — 구독 카드에는 키 칸이 없다.
    expect(within(screen.getByTestId("sub_claude")).queryByRole("button", { name: /API 키/ })).not.toBeInTheDocument();
  });

  it("상태를 받기 전 → 확인 중·카드 없음, busy 동안 다시 확인 비활성", async () => {
    await open(null);
    expect(screen.getByRole("status")).toHaveTextContent("확인 중");
    expect(screen.getByTestId("recheck")).toBeDisabled();
    expect(ids("[data-testid^=sub_], [data-testid^=keyCard_], [data-testid=freeCard]")).toEqual([]);
  });

  it("키링 잠김(overview.keyLocked) → 키 없는 카드도 등록·삭제 막힘, OpenRouter 는 잠금 풀기만 / 모델 조회 실패는 그 카드만 안내(T12.16)", async () => {
    const lockedConn = { keyLocked: true };
    await open(
      ov({ anthropic: lockedConn, openrouter: lockedConn, openai: { keyLast4: "7f3a" }, google: { keyLast4: "9g9g" } }, { keyLocked: true, modelsFailed: ["google"] }),
    );
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("잠김");
    expect(keyCard("openai").getByRole("button", { name: "OpenAI API 키 등록" })).toBeDisabled();
    expect(keyCard("openai").getByRole("button", { name: "OpenAI 더 보기" })).toHaveAttribute("aria-disabled", "true");
    expect(within(screen.getByTestId("freeCard")).queryAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["OpenRouter 잠금 풀기"]);
    expect(keyCard("google").getByText(format("L_AI_MODELS_FAILED"))).toBeInTheDocument();
    expect(keyCard("openai").queryByText(format("L_AI_MODELS_FAILED"))).not.toBeInTheDocument();
  });
});

describe("AiSection 조작", () => {
  it("다시 확인 실패 E_SAVE → 카드 그대로 + 절 위 오류", async () => {
    const { AppError } = await open(ov());
    m.recheck.mockRejectedValueOnce(new AppError("E_SAVE", "settings_recheck E_SAVE", { path: "settings.json" }));
    await userEvent.click(screen.getByTestId("recheck"));
    expect(m.recheck).toHaveBeenCalledTimes(1);
    expect(ids("[data-testid^=sub_]")).toEqual(["sub_claude", "sub_codex", "sub_agy"]);
    expect(screen.getByRole("alert")).toHaveTextContent(`E_SAVE: ${format("E_SAVE", { path: "settings.json" })}`);
  });

  it("키 등록 취소 → 접히고 등록 버튼으로 포커스·다시 펼치면 빈 칸, 저장 실패 뒤 고쳐 쓰면 오류가 사라진다", async () => {
    const { AppError } = await open(ov());
    const add = keyCard("anthropic").getByRole("button", { name: "Anthropic API 키 등록" });
    await userEvent.click(add);
    await userEvent.keyboard("sk-abcd");
    await userEvent.click(keyCard("anthropic").getByRole("button", { name: "취소" }));
    expect(screen.queryByTestId("key_anthropic")).not.toBeInTheDocument();
    expect(add).toHaveFocus();
    await userEvent.click(add);
    const input = screen.getByTestId("key_anthropic");
    expect(input).toHaveValue("");
    expect(m.saveKey).not.toHaveBeenCalled();

    m.saveKey.mockRejectedValueOnce(new AppError("E_KEYSTORE", "settings_save_key E_KEYSTORE"));
    await userEvent.type(input, "sk-abcd1234{Enter}");
    expect(keyCard("anthropic").getByRole("alert")).toHaveTextContent("E_KEYSTORE");
    await userEvent.type(input, "5");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(input).toHaveValue("sk-abcd12345");
  });

  it("키 삭제 확인을 두 번 눌러도 요청은 1번, 끝나면 확인이 닫히고 등록 버튼으로 포커스", async () => {
    await open(ov({ openai: { keyLast4: "7f3a" } }));
    let done!: (v: AiOverview) => void;
    m.removeKey.mockReturnValueOnce(new Promise((r) => (done = r)));
    await userEvent.click(keyCard("openai").getByRole("button", { name: "OpenAI 더 보기" }));
    await userEvent.click(screen.getByRole("menuitem", { name: "키 삭제…" }));
    await userEvent.dblClick(screen.getByTestId("keyDelYes_openai"));
    expect(screen.getByTestId("keyDelYes_openai")).toBeDisabled();
    await act(async () => done(ov()));
    expect(m.removeKey).toHaveBeenCalledExactlyOnceWith("openai");
    expect(keyCard("openai").queryByRole("group")).not.toBeInTheDocument();
    expect(keyCard("openai").getByRole("button", { name: "OpenAI API 키 등록" })).toHaveFocus();
  });

  it("모델을 바꾸면 응답 전에도 고른 값(conns 낙관 갱신)·저장 중 비활성, 응답으로 교체(T2.9)", async () => {
    await open(ov({ openai: { keyLast4: "7f3a" } }));
    let done!: (v: AiOverview) => void;
    m.setModel.mockReturnValueOnce(new Promise((r) => (done = r)));
    const model = () => keyCard("openai").getByRole("combobox", { name: "OpenAI 모델" });
    await userEvent.selectOptions(model(), "openai-2");
    expect(m.setModel).toHaveBeenCalledExactlyOnceWith("openai", "openai-2", "low");
    expect(model()).toHaveValue("openai-2");
    expect(model()).toBeDisabled();
    expect(keyCard("openai").getByRole("combobox", { name: "OpenAI 추론 강도" })).toBeDisabled();
    await act(async () => done(ov({ openai: { keyLast4: "7f3a", choice: { ...conn("openai").choice, model: "openai-2" } } })));
    expect(model()).toHaveValue("openai-2");
    expect(model()).toBeEnabled();
  });

  it("CLI 모델 칸: cliDefault true 면 맨 위 CLI 기본값, false(목록을 읽은 agy)면 없이 읽은 모델만, 글자는 표시 이름·값은 ID (F2 2026-12-16)", async () => {
    const agy = { model: "agy-2", cliDefault: false, effort: null, models: ["agy-1", "agy-2"], efforts: [], shorts: { "agy-1": "Agy One", "agy-2": "Agy Two" } };
    await open(ov({ agy: { choice: agy } }));
    const options = (id: string) => [...(screen.getByTestId(`model_${id}`) as HTMLSelectElement).options].map((o) => [o.value, o.text]);
    expect(options("claude")).toEqual([["", "CLI 기본값"], ["claude-1", "claude-1"], ["claude-2", "claude-2"]]);
    expect(options("agy")).toEqual([["agy-1", "Agy One"], ["agy-2", "Agy Two"]]);
    expect(screen.getByTestId("model_agy")).toHaveValue("agy-2");
  });

  it("claude 는 CLI 기본값 없이 Sonnet·높음, cliDefault false 인 codex 도 없음, 목록 없는 agy(cliDefault true)는 있음 (T18.1)", async () => {
    const codex = { ...conn("codex").choice, cliDefault: false, model: "codex-1" };
    await open(ov({ claude: { choice: CLAUDE_CHOICE }, codex: { choice: codex }, agy: { choice: { ...conn("agy").choice, models: [] } } }));
    const texts = (id: string) => [...(screen.getByTestId(`model_${id}`) as HTMLSelectElement).options].map((o) => o.text);
    expect(texts("claude")).toEqual(["Opus", "Sonnet", "Haiku", "Fable"]);
    expect(screen.getByTestId("model_claude")).toHaveDisplayValue("Sonnet");
    expect(screen.getByTestId("effort_claude")).toHaveDisplayValue("높음");
    expect(texts("codex")).not.toContain("CLI 기본값");
    expect(texts("agy")).toEqual(["CLI 기본값"]);
  });

  it("강도 칸 = 고른 모델의 강도, 모델을 바꾸면 맞춘 강도를 함께 한 번 저장 — 강도 없는 바탕은 null (T18.3)", async () => {
    const byModel: Record<string, settings.Effort[]> = { hydrogen: ["low", "medium", "high", "xhigh"], carbon: ["low", "medium", "high"], plain: [] };
    const agy = (model: string, effort: settings.Effort | null) => ({
      choice: { model, cliDefault: false, effort, models: ["hydrogen", "carbon", "plain"], efforts: byModel.hydrogen, effortsByModel: byModel },
    });
    await open(ov({ agy: agy("hydrogen", "xhigh") }));
    const options = () => [...(screen.getByTestId("effort_agy") as HTMLSelectElement).options].map((o) => o.value);
    expect(options()).toEqual(["low", "medium", "high", "xhigh"]);
    let done!: (v: AiOverview) => void;
    m.setModel.mockReturnValueOnce(new Promise((r) => (done = r)));
    await userEvent.selectOptions(screen.getByTestId("model_agy"), "carbon");
    expect(m.setModel).toHaveBeenCalledExactlyOnceWith("agy", "carbon", "high");
    expect(options()).toEqual(["low", "medium", "high"]);
    expect(screen.getByTestId("effort_agy")).toHaveValue("high");
    await act(async () => done(ov({ agy: agy("carbon", "high") })));

    m.setModel.mockResolvedValueOnce(ov({ agy: agy("plain", null) }));
    await userEvent.selectOptions(screen.getByTestId("model_agy"), "plain");
    expect(m.setModel).toHaveBeenLastCalledWith("agy", "plain", null);
    expect(m.setModel).toHaveBeenCalledTimes(2);
    expect(screen.getByTestId("effort_agy")).toBeDisabled();

    m.setModel.mockResolvedValueOnce(ov({ agy: agy("carbon", "medium") }));
    await userEvent.selectOptions(screen.getByTestId("model_agy"), "carbon");
    expect(m.setModel).toHaveBeenLastCalledWith("agy", "carbon", "medium");
    expect(m.setModel).toHaveBeenCalledTimes(3);
  });
});

describe("기본 AI 칸(F22)", () => {
  const pick = () => screen.getByRole("combobox", { name: "기본 AI" }) as HTMLSelectElement;
  const box = () => within(screen.getByTestId("defaultAi"));
  const options = () => [...pick().options].map((o) => o.text);

  it("기본 AI 묶음은 소개 아래·구독 묶음 위, 이름·설명 줄과 고르기 칸 하나(T21.2)", async () => {
    await open(ov());
    const group = screen.getByRole("region", { name: "기본 AI" });
    const subs = screen.getByRole("heading", { level: 3, name: "구독으로 연결" });
    expect(group.compareDocumentPosition(subs) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.getByText("구독 계정으로 연결하거나 API 키를 등록합니다.").compareDocumentPosition(group) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(group).getByText("시안 생성과 편집기가 처음에 쓰는 AI 입니다.")).toBeInTheDocument();
    expect(within(group).getAllByRole("combobox")).toEqual([pick()]);
  });

  it("안 골랐으면 기본 AI 없음 → 고르면 setDefault(id) 1회, 저장 중 막힘, 응답 개요로 값 표시(T22.1)", async () => {
    await open(ov());
    expect(box().getByRole("status")).toHaveTextContent("기본 AI 없음");
    expect(options()).toEqual(["기본 AI 를 고르세요", "Claude 구독", "Codex 구독", "Antigravity 구독"]);
    let done!: (v: AiOverview) => void;
    m.setDefault.mockReturnValueOnce(new Promise((r) => (done = r)));
    await userEvent.selectOptions(pick(), "codex");
    expect(m.setDefault).toHaveBeenCalledExactlyOnceWith("codex");
    expect(pick()).toBeDisabled();
    await act(async () => done(ov({}, { default: "codex" })));
    expect(pick()).toBeEnabled();
    expect(pick()).toHaveValue("codex");
    expect(box().queryByText("기본 AI 없음")).not.toBeInTheDocument();
    expect(box().queryByText(/기본 AI 를 고르세요/)).not.toBeInTheDocument();
  });

  it("API 키 연결 → 요금 줄, OpenRouter → 무료 줄, 구독 → 줄 없음", async () => {
    const usable = { anthropic: { direct: true, keyLast4: "7f3a" }, openrouter: { direct: true } };
    const notes = () => [format("L_CONN_NOTE_KEY"), format("L_CONN_NOTE_FREE")].filter((t) => box().queryByText(t));
    await open(ov(usable, { default: "anthropic" }));
    expect(notes()).toEqual(["사용한 만큼 요금이 나갑니다."]);
    m.setDefault.mockResolvedValueOnce(ov(usable, { default: "openrouter" }));
    await userEvent.selectOptions(pick(), "openrouter");
    expect(notes()).toEqual(["무료 모델은 느리거나 하루 한도가 있습니다."]);
    m.setDefault.mockResolvedValueOnce(ov(usable, { default: "claude" }));
    await userEvent.selectOptions(pick(), "claude");
    expect(pick()).toHaveValue("claude");
    expect(notes()).toEqual([]);
  });

  it("기본 AI 를 못 쓰면 목록에 상태 글자와 함께 그대로, 다른 값으로 바꾸지 않음 — 못 쓰는 다른 연결은 목록에 없음(T22.4)", async () => {
    await open(ov({ claude: { state: "loginNeeded", lamp: "yellow", direct: false } }, { default: "claude" }));
    expect(pick()).toHaveValue("claude");
    expect(pick()).toHaveDisplayValue("Claude 구독 (로그인 필요)");
    expect(options()).toEqual(["Claude 구독 (로그인 필요)", "Codex 구독", "Antigravity 구독"]);
    expect(m.setDefault).not.toHaveBeenCalled();
  });

  it("저장 실패 → 원래 값으로 되돌리고 오류는 칸 아래", async () => {
    const { AppError } = await open(ov({}, { default: "agy" }));
    m.setDefault.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_default E_SAVE", { path: "settings.json" }));
    await userEvent.selectOptions(pick(), "codex");
    expect(pick()).toHaveValue("agy");
    expect(box().getByRole("alert")).toHaveTextContent("E_SAVE");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });
});

describe("모델 목록 새로 고침(F2 2026-12-16)", () => {
  /** 개요를 받은 뒤 절을 여는 함수를 돌려준다. get 은 같은 개요를 계속 돌려준다(새로 고침 뒤 다시 읽기). */
  async function loaded(overview: AiOverview) {
    vi.resetModules();
    const { loadAiOverview } = await import("./index");
    const { AiSection } = await import("./AiSection");
    m.get.mockResolvedValue(overview);
    await act(() => loadAiOverview());
    return () => render(<AiSection />);
  }
  const refreshed = () => m.refreshModels.mock.calls.map(([id]) => id);

  it("절을 열면 목록을 읽는 direct 연결(HTTP·agy·codex)만 한 번, claude 0회 → 진행 중·끝난 뒤 60초 안에는 다시 열어도 부르지 않음 → 끝나면 개요를 다시 읽음", async () => {
    const show = await loaded(ov({ openai: { direct: true, keyLast4: "7f3a" } }));
    let done!: () => void;
    m.refreshModels.mockReturnValue(new Promise<void>((r) => (done = r)));
    show().unmount();
    expect(refreshed()).toEqual(["codex", "agy", "openai"]);
    show().unmount();
    expect(m.refreshModels).toHaveBeenCalledTimes(3);
    expect(m.get).toHaveBeenCalledOnce();
    await act(async () => done());
    expect(m.get).toHaveBeenCalledTimes(2);
    const t = Date.now();
    const clock = vi.spyOn(Date, "now").mockReturnValue(t + 59_000);
    show().unmount();
    expect(m.refreshModels).toHaveBeenCalledTimes(3);
    clock.mockReturnValue(t + 61_000);
    show();
    clock.mockRestore();
    expect(m.refreshModels).toHaveBeenCalledTimes(6);
  });

  it("새로 고침이 실패해도 알림 없이 다시 읽은 개요의 조회 실패 안내만 그 카드에", async () => {
    const show = await loaded(ov({ openai: { direct: true, keyLast4: "7f3a" } }));
    const { AppError } = await import("../../ipc");
    m.refreshModels.mockRejectedValue(new AppError("E_NETWORK", "settings_refresh_models E_NETWORK"));
    m.get.mockResolvedValue(ov({ openai: { direct: true, keyLast4: "7f3a" } }, { modelsFailed: ["openai"] }));
    show();
    expect(await keyCard("openai").findByText(format("L_AI_MODELS_FAILED"))).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
