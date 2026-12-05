import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, app, smoke, update, type AiOverview, type ProviderRowDto } from "../ipc";
import { AppFrame } from "./AppFrame";

// aiStore 는 모듈 단위 상태라 배지 테스트는 resetModules 로 새로 불러온다. 그때도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({
  app: { version: vi.fn() },
  update: { check: vi.fn(), install: vi.fn() },
  smoke: { ready: vi.fn() },
  settings: { get: vi.fn(), recheck: vi.fn(), setOrder: vi.fn(), setAuth: vi.fn(), saveKey: vi.fn(), removeKey: vi.fn() },
}));

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  ...m,
}));

const checkMock = vi.mocked(update.check);
const readyMock = vi.mocked(smoke.ready);
const versionMock = vi.mocked(app.version);

const CHECK_FAILED = "업데이트를 확인하지 못했습니다";

beforeEach(() => {
  checkMock.mockReset();
  readyMock.mockReset().mockResolvedValue(undefined);
  versionMock.mockReset().mockResolvedValue("0.0.1");
  // 기본은 첫 확인이 끝나지 않은 상태(배지 "확인 중").
  m.settings.get.mockReset().mockReturnValue(new Promise(() => {}));
});

describe("AppFrame 업데이트 확인", () => {
  it("none → 알림줄·상태줄 문구 없음, smoke.ready(home, none) 1회", async () => {
    checkMock.mockResolvedValueOnce({ status: "none" });
    render(<AppFrame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "none" });
    expect(checkMock).toHaveBeenCalledOnce();
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();
    expect(screen.queryByText(CHECK_FAILED)).not.toBeInTheDocument();
  });

  it("available → 알림줄 표시, smoke.ready update=available:<ver>", async () => {
    checkMock.mockResolvedValueOnce({ status: "available", version: "0.2.0" });
    render(<AppFrame />);
    expect(await screen.findByText("새 버전 0.2.0 —")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "available:0.2.0" }));
    expect(screen.queryByText(CHECK_FAILED)).not.toBeInTheDocument();
  });

  it("failed → 상태줄 문구, 알림줄 없음, smoke.ready update=failed", async () => {
    checkMock.mockResolvedValueOnce({ status: "failed" });
    render(<AppFrame />);
    expect(await screen.findByText(CHECK_FAILED)).toBeInTheDocument();
    expect(screen.queryByText(/새 버전/)).not.toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "failed" }));
  });

  it("check 가 E_IPC 로 실패해도 failed 와 같이 상태줄 문구로 보인다", async () => {
    checkMock.mockRejectedValueOnce(new AppError("E_IPC", "update_check E_IPC", { cmd: "update_check" }));
    render(<AppFrame />);
    expect(await screen.findByText(CHECK_FAILED)).toBeInTheDocument();
    await waitFor(() => expect(readyMock).toHaveBeenCalledWith({ screen: "home", update: "failed" }));
  });

  it("smoke.ready 는 확인이 끝난 뒤 그때의 화면으로 1회 부른다", async () => {
    let resolveCheck: (v: update.UpdateCheck) => void = () => {};
    checkMock.mockReturnValueOnce(new Promise((r) => (resolveCheck = r)));
    render(<AppFrame />);
    await userEvent.click(screen.getByRole("button", { name: "프리셋" }));
    expect(readyMock).not.toHaveBeenCalled();
    resolveCheck({ status: "none" });
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(readyMock).toHaveBeenCalledWith({ screen: "presets", update: "none" });
  });

  it("StrictMode 에서도 update.check·smoke.ready 는 각 1회", async () => {
    checkMock.mockResolvedValue({ status: "none" });
    render(
      <StrictMode>
        <AppFrame />
      </StrictMode>,
    );
    await waitFor(() => expect(readyMock).toHaveBeenCalled());
    expect(checkMock).toHaveBeenCalledOnce();
    expect(readyMock).toHaveBeenCalledOnce();
  });

  it("smoke.ready 실패는 삼키고 화면은 계속", async () => {
    checkMock.mockResolvedValueOnce({ status: "none" });
    readyMock.mockRejectedValueOnce(new AppError("E_IPC", "smoke_ready E_IPC", { cmd: "smoke_ready" }));
    render(<AppFrame />);
    await waitFor(() => expect(readyMock).toHaveBeenCalledOnce());
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
  });
});

describe("AppFrame 화면·상태줄", () => {
  beforeEach(() => {
    checkMock.mockResolvedValue({ status: "none" });
  });

  it("사이드바 클릭 → 화면 제목이 바뀐다", async () => {
    render(<AppFrame />);
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "편집" }));
    expect(screen.getByRole("heading", { name: "편집" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "홈" })).not.toBeInTheDocument();
  });

  it("상태줄에 v 접두 버전과 connBadge", async () => {
    render(<AppFrame />);
    expect(await screen.findByText("v0.0.1")).toBeInTheDocument();
    expect(screen.getByTestId("connBadge")).toHaveTextContent("AI: 확인 중");
  });
});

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
  dot: "green",
  ...over,
});

// 명세 F2 예시: Claude 만료·Codex 미설치·Gemini 로그인됨(무료) → 기본 agy, 점 노랑.
const EXAMPLE: AiOverview = {
  rows: [
    row("claude", "Claude", { login: "expired", plan: "unknown", dot: "red" }),
    row("codex", "ChatGPT/Codex", { installed: false, login: "loggedOut", plan: "unknown", dot: "gray" }),
    row("agy", "Gemini/Antigravity", { plan: "free", imageInput: false, keySupported: false, dot: "yellow" }),
  ],
  order: ["claude", "codex", "agy"],
  badge: "provider",
  defaultProvider: "agy",
};

const NONE_INSTALLED: AiOverview = {
  ...EXAMPLE,
  rows: EXAMPLE.rows.map((r) => ({ ...r, installed: false, login: "loggedOut", dot: "gray" })),
  badge: "none",
  defaultProvider: null,
};

/** aiStore(load 1회 표식·overview)를 비운 AppFrame. */
async function freshFrame() {
  vi.resetModules();
  return (await import("./AppFrame")).AppFrame;
}

describe("AppFrame AI 배지·설정 모달(F2)", () => {
  beforeEach(() => {
    checkMock.mockResolvedValue({ status: "none" });
  });

  it("첫 확인 전 → AI: 확인 중, 점 회색", async () => {
    const Frame = await freshFrame();
    render(<Frame />);
    expect(screen.getByTestId("connBadge")).toHaveTextContent("AI: 확인 중");
    expect(screen.getByTestId("connBadgeDot").className).toMatch(/gray/);
  });

  it("명세 예시(기본 agy 무료) → AI: Gemini/Antigravity, 점 노랑 (T2.1)", async () => {
    m.settings.get.mockResolvedValueOnce(EXAMPLE);
    const Frame = await freshFrame();
    render(<Frame />);
    expect(await screen.findByText("AI: Gemini/Antigravity")).toBeInTheDocument();
    expect(screen.getByTestId("connBadgeDot").className).toMatch(/yellow/);
  });

  it("셋 다 미설치 → AI: 없음, 점 회색 (T2.5)", async () => {
    m.settings.get.mockResolvedValueOnce(NONE_INSTALLED);
    const Frame = await freshFrame();
    render(<Frame />);
    expect(await screen.findByText("AI: 없음")).toBeInTheDocument();
    expect(screen.getByTestId("connBadgeDot").className).toMatch(/gray/);
  });

  it("배지 클릭 → 설정 모달 열림, 닫기 → 닫힘", async () => {
    m.settings.get.mockResolvedValueOnce(EXAMPLE);
    const Frame = await freshFrame();
    render(<Frame />);
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "AI: Gemini/Antigravity" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await userEvent.click(screen.getByTestId("close"));
    expect(screen.queryByTestId("settings")).not.toBeInTheDocument();
  });

  it("사이드바 설정 → 화면 전환 없이 설정 모달", async () => {
    const Frame = await freshFrame();
    render(<Frame />);
    await userEvent.click(screen.getByRole("button", { name: "설정" }));
    expect(screen.getByTestId("settings")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "홈" })).toBeInTheDocument();
  });

  it("StrictMode 에서도 settings_get 은 1회", async () => {
    m.settings.get.mockResolvedValueOnce(EXAMPLE);
    const Frame = await freshFrame();
    render(
      <StrictMode>
        <Frame />
      </StrictMode>,
    );
    expect(await screen.findByText("AI: Gemini/Antigravity")).toBeInTheDocument();
    expect(m.settings.get).toHaveBeenCalledOnce();
  });
});
