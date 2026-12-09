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
  setAuth: vi.fn(),
  saveKey: vi.fn(),
  removeKey: vi.fn(),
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
  auth: "account",
  keySupported: true,
  keyLast4: null,
  keyLocked: false,
  unusableReason: null,
  dot: "green",
  ...over,
});

// 명세 F2 예시: Claude 만료·Codex 미설치·Gemini 로그인됨(무료) → 점 빨강·회색·초록.
const EXAMPLE: AiOverview = {
  rows: [
    row("claude", "Claude", { login: "expired", plan: "unknown", unusableReason: "expired", dot: "red" }),
    row("codex", "ChatGPT/Codex", { installed: false, login: "loggedOut", plan: "unknown", unusableReason: "notInstalled", dot: "gray" }),
    row("agy", "Gemini/Antigravity", { plan: "free", imageInput: false, keySupported: false }),
  ],
  order: ["claude", "codex", "agy"],
  badge: "provider",
  defaultProvider: "agy",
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

/** 표의 행 순서대로 첫 칸 뒤 제공자 이름. */
const names = () => within(screen.getByTestId("provRows")).getAllByRole("row").map((r) => r.querySelector("b")?.textContent);
const rowOf = (name: string) => screen.getByText(name).closest("tr") as HTMLElement;

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
});

describe("SettingsDialog 표시", () => {
  it("명세 예시 → 3행 문구·점 클래스·설치 안내(T2.1)", async () => {
    await open(EXAMPLE);
    expect(screen.getByRole("heading", { name: format("L_AI_TITLE") })).toBeInTheDocument();
    expect(screen.getByText(format("L_AI_HINT_INTRO"))).toBeInTheDocument();
    expect(screen.getByText(format("L_AI_HINT_AUTO"))).toBeInTheDocument();
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(
      ["ORDER", "PROVIDER", "INSTALL", "LOGIN", "PLAN", "IMAGE", "AUTH"].map((c) => format(`L_AI_COL_${c}`)),
    );
    expect(names()).toEqual(["Claude", "ChatGPT/Codex", "Gemini/Antigravity"]);

    const claude = within(rowOf("Claude"));
    expect(claude.getByText("만료")).toBeInTheDocument();
    expect(claude.getByText("설치됨")).toBeInTheDocument();
    const codex = within(rowOf("ChatGPT/Codex"));
    expect(codex.getByText("미설치")).toBeInTheDocument();
    expect(codex.getByText(format("L_AI_GUIDE_INSTALL_CODEX"))).toBeInTheDocument();
    const agy = within(rowOf("Gemini/Antigravity"));
    expect(agy.getByText("무료")).toBeInTheDocument();
    expect(agy.getByText("텍스트로 대체")).toBeInTheDocument();
    expect(screen.queryByText(format("L_AI_GUIDE_INSTALL_CLAUDE"))).not.toBeInTheDocument();

    expect(screen.getByTestId("dot_claude").className).toMatch(/red/);
    expect(screen.getByTestId("dot_codex").className).toMatch(/gray/);
    expect(screen.getByTestId("dot_agy").className).toMatch(/green/);
  });

  it("셋 다 미설치 → 각 행에 설치 안내(T2.5)", async () => {
    await open(NONE_INSTALLED);
    for (const id of ["CLAUDE", "CODEX", "AGY"]) expect(screen.getByText(format(`L_AI_GUIDE_INSTALL_${id}`))).toBeInTheDocument();
    expect(screen.getAllByText("미설치")).toHaveLength(3);
  });

  it("키 없는 행은 API 키 선택 비활성, 키 있는 행은 가능(T2.6)", async () => {
    await open({ ...EXAMPLE, rows: EXAMPLE.rows.map((r) => (r.id === "codex" ? { ...r, keyLast4: "7f3a" } : r)) });
    const apiKey = (id: string) => within(screen.getByTestId(`auth_${id}`)).getByRole("option", { name: "API 키" });
    expect(apiKey("claude")).toBeDisabled();
    expect(apiKey("codex")).toBeEnabled();
    expect(screen.getByText("API 키 ••••7f3a")).toBeInTheDocument();
  });

  it("키 방식 미지원(agy)은 키 입력 대신 안내 문구", async () => {
    await open(EXAMPLE);
    expect(screen.queryByTestId("key_agy")).not.toBeInTheDocument();
    expect(within(rowOf("Gemini/Antigravity")).getByText(format("L_AI_KEY_UNSUPPORTED"))).toBeInTheDocument();
    expect(within(screen.getByTestId("auth_agy")).getByRole("option", { name: "API 키" })).toBeDisabled();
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

  it("키에 공백 → 즉시 오류, 저장 비활성, ipc 미호출", async () => {
    await open(EXAMPLE);
    await userEvent.type(screen.getByTestId("key_claude"), "ab cd");
    expect(screen.getByRole("alert")).toHaveTextContent("E_FORMAT");
    const save = within(rowOf("Claude")).getByRole("button", { name: "저장" });
    expect(save).toBeDisabled();
    await userEvent.click(save);
    expect(m.saveKey).not.toHaveBeenCalled();
  });

  it("저장 성공 → 끝 4자리 표시, 입력은 비워진다", async () => {
    await open(EXAMPLE);
    const withKey = (last4: string | null) => ({ ...EXAMPLE, rows: EXAMPLE.rows.map((r) => (r.id === "claude" ? { ...r, keyLast4: last4 } : r)) });
    m.saveKey.mockResolvedValueOnce(withKey("1234"));
    await userEvent.type(screen.getByTestId("key_claude"), "sk-abcd1234");
    await userEvent.click(within(rowOf("Claude")).getByRole("button", { name: "저장" }));
    expect(m.saveKey).toHaveBeenCalledWith("claude", "sk-abcd1234");
    expect(screen.getByText("API 키 ••••1234")).toBeInTheDocument();
    expect(screen.queryByTestId("key_claude")).not.toBeInTheDocument();

    // 키 삭제 뒤 다시 나타난 입력 칸이 비어 있어야 원문이 state 에 남지 않은 것이다.
    m.removeKey.mockResolvedValueOnce(withKey(null));
    await userEvent.click(screen.getByTestId("keyDel_claude"));
    expect(m.removeKey).toHaveBeenCalledWith("claude");
    expect(screen.getByTestId("key_claude")).toHaveValue("");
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
