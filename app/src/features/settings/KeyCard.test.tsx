import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, settings } from "../../ipc";
import { makeOverview } from "../../ipc/overview.testkit";

const m = vi.hoisted(() => ({
  get: vi.fn(),
  saveKey: vi.fn(),
  removeKey: vi.fn(),
  unlockKeys: vi.fn(),
  setModel: vi.fn(),
  login: vi.fn(),
  loginCancel: vi.fn(),
  logout: vi.fn(),
}));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
}));

type Conn = settings.ConnRow;
type OnEvent = (e: settings.LoginEvent) => void;

const KEYS: settings.KeyConnId[] = ["anthropic", "openai", "google"];
const conn = (id: settings.ConnId, over: Partial<Conn> = {}): Conn => ({
  id,
  group: id === "openrouter" ? "free" : "key",
  transport: "http",
  state: null,
  lamp: null,
  direct: over.keyLast4 != null,
  keyLast4: null,
  keyLocked: false,
  imageInput: id !== "openrouter",
  choice:
    id === "openrouter"
      ? { model: null, cliDefault: true, effort: null, models: ["or/a:free", "or/b:free"], efforts: [] }
      : { model: null, cliDefault: true, effort: "low", models: [`${id}-1`, `${id}-2`], efforts: ["low", "high"] },
  ...over,
});
/** 키 연결 3개 + OpenRouter. 덮어쓰지 않은 연결은 키 없음. */
const ov = (over: Partial<Record<settings.ConnId, Partial<Conn>>> = {}, extra: Partial<AiOverview> = {}): AiOverview =>
  makeOverview({ conns: [...KEYS, "openrouter" as const].map((id) => conn(id, over[id])), ...extra });

/** 저장소는 모듈 단위 상태라 테스트마다 새로 불러온다. 카드 props 는 F6b 의 AiSection 처럼 개요에서 만든다. */
async function open(overview: AiOverview) {
  vi.resetModules();
  const { loadAiOverview, useAiOverview } = await import("./index");
  const { KeyCard } = await import("./KeyCard");
  const { FreeCard } = await import("./FreeCard");
  const { AppError } = await import("../../ipc");
  function Cards() {
    const { overview: o, busy } = useAiOverview();
    if (!o) return null;
    return (
      <ul>
        {o.conns.map((c) => {
          const p = { conn: c, busy, locked: o.keyLocked, listFailed: o.modelsFailed.includes(c.id) };
          return c.group === "key" ? <KeyCard key={c.id} {...p} /> : <FreeCard key={c.id} {...p} />;
        })}
      </ul>
    );
  }
  m.get.mockResolvedValueOnce(overview);
  render(<Cards />);
  await act(() => loadAiOverview());
  return { AppError };
}

const card = (id: string) => within(screen.getByTestId(id === "openrouter" ? "freeCard" : `keyCard_${id}`));
const names = (id: string) => card(id).queryAllByRole("button").map((b) => b.getAttribute("aria-label") ?? b.textContent);

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("T2.6 대체 키 카드 상태(끝 4자리만)", () => {
  it("키 없음 → 등록만·모델 칸 없음 / 키 있음 → 끝 4자리·삭제·모델 칸 / 4자 이하 키는 전부 가림", async () => {
    await open(ov({ openai: { keyLast4: "7f3a" }, google: { keyLast4: "" } }));
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("키 없음");
    expect(names("anthropic")).toEqual(["Anthropic API 키 등록"]);
    expect(card("anthropic").queryByRole("combobox")).not.toBeInTheDocument();

    expect(screen.getByTestId("keyState_openai")).toHaveTextContent(/^••••7f3a$/);
    expect(names("openai")).toEqual(["OpenAI API 키 등록", "OpenAI 더 보기"]);
    expect(card("openai").getByRole("combobox", { name: "OpenAI 모델" })).toHaveValue("openai-1");
    expect(screen.getByTestId("keyState_google")).toHaveTextContent(/^••••$/);
  });

  it("강도를 지원하지 않는 키 연결이면 강도 칸은 지원 안 함·비활성", async () => {
    await open(ov({ google: { keyLast4: "g000", choice: { model: null, cliDefault: true, effort: null, models: ["google-1"], efforts: [] } } }));
    const effort = card("google").getByRole("combobox", { name: "Google 추론 강도" });
    expect(effort).toHaveDisplayValue("지원 안 함");
    expect(effort).toBeDisabled();
    expect(card("google").getByRole("combobox", { name: "Google 모델" })).toBeEnabled();
  });

  it("모델 목록 조회 실패면 회색 안내", async () => {
    await open(ov({ openai: { keyLast4: "7f3a" } }, { modelsFailed: ["openai"] }));
    expect(card("openai").getByText("목록을 받아 오지 못해 기본 목록을 보입니다")).toBeInTheDocument();
  });
});

describe("T2.8 키 입력·저장(화면)", () => {
  it("1~512 코드 포인트, 공백·513자는 즉시 오류로 저장 막음", async () => {
    const user = userEvent.setup();
    await open(ov());
    await user.click(card("anthropic").getByRole("button", { name: "Anthropic API 키 등록" }));
    const input = card("anthropic").getByLabelText("Anthropic API 키");
    expect(input).toHaveAttribute("type", "password");
    expect(input).toHaveFocus();
    const save = card("anthropic").getByRole("button", { name: "저장" });
    expect(save).toBeDisabled();

    await user.paste("가".repeat(512));
    expect(save).toBeEnabled();
    expect(card("anthropic").queryByRole("alert")).not.toBeInTheDocument();
    await user.type(input, "x");
    expect(save).toBeDisabled();
    expect(card("anthropic").getByRole("alert")).toHaveTextContent("E_FORMAT");
    await user.clear(input);
    await user.type(input, "a b");
    expect(card("anthropic").getByRole("alert")).toHaveTextContent("E_FORMAT");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(m.saveKey).not.toHaveBeenCalled();
  });

  it("T14.5 키 형식 오류의 칸 이름은 문구 키 — apiKey 원문 없이 ko·en 칸 이름", async () => {
    const user = userEvent.setup();
    await open(ov());
    const { setLanguage } = await import("../../ui/messages");
    await user.click(card("anthropic").getByRole("button", { name: "Anthropic API 키 등록" }));
    const input = card("anthropic").getByLabelText("Anthropic API 키");
    await user.type(input, " ");
    const alert = () => card("anthropic").getByRole("alert");
    expect(alert()).toHaveTextContent("API 키 형식이");
    expect(alert()).not.toHaveTextContent("apiKey");
    act(() => setLanguage("en"));
    await user.type(input, " ");
    expect(alert()).toHaveTextContent("API key: Check the format");
    expect(alert()).not.toHaveTextContent("apiKey");
    act(() => setLanguage("ko"));
  });

  it("저장 인자·성공하면 닫고 끝 4자리만, 원문은 DOM 어디에도 없음", async () => {
    const user = userEvent.setup();
    await open(ov());
    const add = card("openai").getByRole("button", { name: "OpenAI API 키 등록" });
    await user.click(add);
    expect(add).toHaveAttribute("aria-expanded", "true");
    const input = card("openai").getByLabelText("OpenAI API 키");
    await user.type(input, "sk-secret-9z9z");
    expect(input).not.toHaveAttribute("value");
    m.saveKey.mockResolvedValueOnce(ov({ openai: { keyLast4: "9z9z" } }));
    await user.keyboard("{Enter}");
    expect(m.saveKey).toHaveBeenCalledExactlyOnceWith("openai", "sk-secret-9z9z");
    expect(card("openai").queryByLabelText("OpenAI API 키")).not.toBeInTheDocument();
    expect(screen.getByTestId("keyState_openai")).toHaveTextContent("••••9z9z");
    expect(document.body.innerHTML).not.toContain("sk-secret");
    expect(add).toHaveFocus();
  });

  it("저장 실패 → 원복(키 없음), 넣은 값 유지, 오류는 칸 아래", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(ov());
    await user.click(card("google").getByRole("button", { name: "Google API 키 등록" }));
    const input = card("google").getByLabelText("Google API 키");
    await user.type(input, "AIza-bad");
    m.saveKey.mockRejectedValueOnce(new AppError("E_KEYSTORE", "settings_save_key E_KEYSTORE", {}));
    await user.click(card("google").getByRole("button", { name: "저장" }));
    expect(card("google").getByRole("alert")).toHaveTextContent("E_KEYSTORE");
    expect(input).toHaveValue("AIza-bad");
    expect(input).toHaveAttribute("aria-describedby");
    expect(screen.getByTestId("keyState_google")).toHaveTextContent("키 없음");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });

  it("키 삭제는 확인(삭제·취소) 뒤에만", async () => {
    const user = userEvent.setup();
    await open(ov({ anthropic: { keyLast4: "a1b2" } }));
    const del = async () => {
      await user.click(card("anthropic").getByRole("button", { name: "Anthropic 더 보기" }));
      await user.click(screen.getByRole("menuitem", { name: "키 삭제…" }));
    };
    await del();
    const ask = card("anthropic").getByRole("group", { name: "Anthropic API 키를 삭제할까요?" });
    expect(within(ask).getByRole("button", { name: "취소" })).toHaveFocus();
    await user.click(within(ask).getByRole("button", { name: "취소" }));
    expect(m.removeKey).not.toHaveBeenCalled();

    await del();
    m.removeKey.mockResolvedValueOnce(ov());
    await user.click(card("anthropic").getByRole("button", { name: "삭제" }));
    expect(m.removeKey).toHaveBeenCalledExactlyOnceWith("anthropic");
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("키 없음");
    expect(card("anthropic").queryByRole("group")).not.toBeInTheDocument();
  });

  it("모델·강도는 바로 저장, 실패하면 저장된 값으로 되돌리고 오류는 그 카드에", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(ov({ anthropic: { keyLast4: "a1b2" } }));
    m.setModel.mockResolvedValueOnce(ov({ anthropic: { keyLast4: "a1b2", choice: { ...conn("anthropic").choice, model: "anthropic-2" } } }));
    await user.selectOptions(card("anthropic").getByRole("combobox", { name: "Anthropic 모델" }), "anthropic-2");
    expect(m.setModel).toHaveBeenCalledWith("anthropic", "anthropic-2", "low");
    expect(card("anthropic").getByRole("combobox", { name: "Anthropic 모델" })).toHaveValue("anthropic-2");

    m.setModel.mockRejectedValueOnce(new AppError("E_SAVE", "settings_set_model E_SAVE", { path: "settings.json" }));
    await user.selectOptions(card("anthropic").getByRole("combobox", { name: "Anthropic 추론 강도" }), "high");
    expect(m.setModel).toHaveBeenLastCalledWith("anthropic", "anthropic-2", "high");
    expect(card("anthropic").getByRole("combobox", { name: "Anthropic 추론 강도" })).toHaveValue("low");
    expect(card("anthropic").getByRole("alert")).toHaveTextContent("E_SAVE");
  });
});

describe("T12.16 키링 잠김 → 키·OpenRouter 조작 모두 막음", () => {
  const lockedOv = () =>
    ov({ anthropic: { keyLocked: true }, openrouter: { keyLocked: true } }, { keyLocked: true });

  it("잠긴 카드는 잠김 + 잠금 풀기, 나머지 키 등록·OpenRouter 연결 막힘, 잠금 풀기 뒤 정상", async () => {
    const user = userEvent.setup();
    await open(lockedOv());
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("잠김");
    expect(names("anthropic")).toEqual(["Anthropic 잠금 풀기"]);
    expect(card("openai").getByRole("button", { name: "OpenAI API 키 등록" })).toBeDisabled();
    expect(screen.getByTestId("freeState")).toHaveTextContent("잠김");
    expect(names("openrouter")).toEqual(["OpenRouter 잠금 풀기"]);
    expect(card("openrouter").queryByRole("combobox")).not.toBeInTheDocument();

    // 잠금 해제 창을 닫으면 오류 없이 잠긴 개요가 온다.
    m.unlockKeys.mockResolvedValueOnce(lockedOv());
    await user.click(card("anthropic").getByRole("button", { name: "Anthropic 잠금 풀기" }));
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("잠김");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    m.unlockKeys.mockResolvedValueOnce(ov({ anthropic: { keyLast4: "a1b2" }, openrouter: { direct: true } }));
    await user.click(card("anthropic").getByRole("button", { name: "Anthropic 잠금 풀기" }));
    expect(m.unlockKeys).toHaveBeenCalledTimes(2);
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("••••a1b2");
    expect(card("openai").getByRole("button", { name: "OpenAI API 키 등록" })).toBeEnabled();
    expect(card("openrouter").getByRole("button", { name: "OpenRouter 연결 해제" })).toBeEnabled();
  });

  it("잠금 풀기 실패 → 잠김 유지, 오류는 그 카드에", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(lockedOv());
    m.unlockKeys.mockRejectedValueOnce(new AppError("E_KEY_UNLOCK", "settings_unlock_keys E_KEY_UNLOCK", {}));
    await user.click(card("anthropic").getByRole("button", { name: "Anthropic 잠금 풀기" }));
    expect(card("anthropic").getByRole("alert")).toHaveTextContent("E_KEY_UNLOCK");
    expect(screen.getByTestId("keyState_anthropic")).toHaveTextContent("잠김");
  });

  it("OpenRouter 잠김 → 잠금 풀기: 실패는 그 카드에 잠김 유지, 풀린 뒤 연결됨·연결 해제·모델 칸", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(lockedOv());
    const unlock = card("openrouter").getByRole("button", { name: "OpenRouter 잠금 풀기" });
    m.unlockKeys.mockRejectedValueOnce(new AppError("E_KEY_UNLOCK", "settings_unlock_keys E_KEY_UNLOCK", {}));
    await user.click(unlock);
    expect(card("openrouter").getByRole("alert")).toHaveTextContent("E_KEY_UNLOCK: 잠금을 풀지 못했습니다. 잠시 뒤 다시 시도하세요");
    expect(screen.getByTestId("freeState")).toHaveTextContent("잠김");
    expect(screen.getAllByRole("alert")).toHaveLength(1);

    m.unlockKeys.mockResolvedValueOnce(ov({ openrouter: { direct: true } }));
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter 잠금 풀기" }));
    expect(m.unlockKeys).toHaveBeenCalledTimes(2);
    expect(screen.getByTestId("freeState")).toHaveTextContent("연결됨");
    expect(card("openrouter").queryByRole("alert")).not.toBeInTheDocument();
    expect(names("openrouter")).toEqual(["OpenRouter 연결 해제"]);
    expect(card("openrouter").getByRole("button", { name: "OpenRouter 연결 해제" })).toBeEnabled();
    expect(card("openrouter").getByRole("combobox", { name: "OpenRouter 모델" })).toHaveValue("or/a:free");
  });
});

describe("T2.8 OpenRouter 로그인·취소·연결 해제(화면)", () => {
  it("연결 → 진행·취소(시작 중엔 막음) → 취소됨", async () => {
    const user = userEvent.setup();
    await open(ov());
    expect(card("openrouter").getByText("무료 모델")).toBeInTheDocument();
    expect(screen.getByTestId("freeState")).toBeEmptyDOMElement();
    let emit: OnEvent = () => {};
    let resolve: (off: () => void) => void = () => {};
    m.login.mockImplementationOnce((_c: string, _s: boolean, on: OnEvent) => {
      emit = on;
      return new Promise((r) => (resolve = r));
    });
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" }));
    expect(m.login).toHaveBeenCalledWith("openrouter", false, expect.any(Function));
    expect(screen.getByTestId("freeState")).toHaveTextContent("로그인하는 중…");
    expect(card("openrouter").getByText("브라우저에서 로그인을 마치세요")).toBeInTheDocument();
    expect(card("openrouter").queryByRole("textbox")).not.toBeInTheDocument();
    const stop = card("openrouter").getByRole("button", { name: "OpenRouter 로그인 취소" });
    expect(stop).toBeDisabled();

    await act(async () => resolve(() => {}));
    act(() => emit({ type: "started" }));
    expect(stop).toBeEnabled();
    m.loginCancel.mockResolvedValueOnce(undefined);
    await user.click(stop);
    expect(m.loginCancel).toHaveBeenCalledWith("openrouter");
    m.get.mockResolvedValueOnce(ov());
    await act(async () => emit({ type: "cancelled" }));
    expect(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" })).toBeEnabled();
  });

  it("finished 개요에서 OpenRouter 가 direct true·keyLast4 null 이면 연결됨·연결 해제·모델 칸, 연결 해제 → logout(openrouter), 실패는 카드에", async () => {
    const user = userEvent.setup();
    const { AppError } = await open(ov());
    let emit: OnEvent = () => {};
    m.login.mockImplementationOnce(async (_c: string, _s: boolean, on: OnEvent) => {
      emit = on;
      return () => {};
    });
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" }));
    await act(async () => emit({ type: "finished", overview: ov({ openrouter: { direct: true } }) }));
    expect(screen.getByTestId("freeState")).toHaveTextContent("연결됨");
    expect(names("openrouter")).toEqual(["OpenRouter 연결 해제"]);
    expect(card("openrouter").getByRole("combobox", { name: "OpenRouter 모델" })).toHaveValue("or/a:free");
    expect(card("openrouter").getByRole("combobox", { name: "OpenRouter 추론 강도" })).toBeDisabled();

    m.logout.mockRejectedValueOnce(new AppError("E_KEYSTORE", "settings_logout E_KEYSTORE", {}));
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter 연결 해제" }));
    expect(m.logout).toHaveBeenCalledWith("openrouter");
    expect(card("openrouter").getByRole("alert")).toHaveTextContent("E_KEYSTORE");
    expect(screen.getByTestId("freeState")).toHaveTextContent("연결됨");

    m.logout.mockResolvedValueOnce(ov());
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter 연결 해제" }));
    expect(screen.getByTestId("freeState")).toBeEmptyDOMElement();
    expect(card("openrouter").queryByRole("alert")).not.toBeInTheDocument();
  });

  it("finished 개요에서 OpenRouter 가 direct false·keyLast4 null 이면 OpenRouter로 연결", async () => {
    const user = userEvent.setup();
    await open(ov());
    let emit: OnEvent = () => {};
    m.login.mockImplementationOnce(async (_c: string, _s: boolean, on: OnEvent) => {
      emit = on;
      return () => {};
    });
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" }));
    await act(async () => emit({ type: "finished", overview: ov({ openrouter: { direct: false } }) }));
    expect(screen.getByTestId("freeState")).toBeEmptyDOMElement();
    expect(names("openrouter")).toEqual(["OpenRouter로 연결"]);
    expect(card("openrouter").queryByRole("combobox")).not.toBeInTheDocument();
  });

  it("로그인 실패 이벤트는 카드 안에, 다시 연결할 수 있다", async () => {
    const user = userEvent.setup();
    await open(ov());
    let emit: OnEvent = () => {};
    m.login.mockImplementationOnce(async (_c: string, _s: boolean, on: OnEvent) => {
      emit = on;
      return () => {};
    });
    await user.click(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" }));
    m.get.mockResolvedValueOnce(ov());
    await act(async () => emit({ type: "failed", code: "E_LOGIN", message: "x", params: {} }));
    expect(card("openrouter").getByRole("alert")).toHaveTextContent("E_LOGIN");
    expect(card("openrouter").getByRole("button", { name: "OpenRouter로 연결" })).toBeEnabled();
  });
});
