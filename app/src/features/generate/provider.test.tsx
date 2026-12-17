import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, presets } from "../../ipc";
import { makeOverview, subConn, subConns } from "../../ipc/overview.testkit";
import { providerError } from "./generateDraft";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({ get: vi.fn() }));
const j = vi.hoisted(() => ({ generate: vi.fn(), cancel: vi.fn() }));

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  settings: m,
  jobs: j,
}));

// Claude·Codex 사용 가능, Gemini 는 사용 불가(로그인 필요). 기본 AI = Claude.
const AGY_OFF = subConn("agy", { state: "loginNeeded" });
const OV = makeOverview({ ...subConns(subConn("claude"), subConn("codex"), AGY_OFF), default: "claude" });
// 쓸 수 있는 연결은 있지만 기본 AI 는 안 고름 — 자동으로 실행되면 안 된다(F22).
const AUTO_ONLY = makeOverview({ ...subConns(subConn("claude"), subConn("codex"), AGY_OFF), default: null });
const NONE = makeOverview({ ...subConns(...OV.order.map((id) => subConn(id, { state: "notInstalled" }))), default: null });
const CODEX_EXPIRED = makeOverview({ ...subConns(subConn("claude"), subConn("codex", { state: "loginNeeded" }), AGY_OFF), default: "claude" });

const PRESET: presets.PresetSummary = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" };
const NO_PROVIDER = "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다";
// 판정 문구는 연결 짧은 이름·구독 카드 상태 글자(백엔드 select 와 같음).
const CODEX_UNUSABLE = "E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요";

const openSettings = vi.fn();
const settingsButton = () => screen.queryByRole("button", { name: "설정 열기" });
const connBtn = () => screen.getByRole("button", { name: /^연결:/ });
const connRow = (name: string) => screen.getByRole("menuitemradio", { name: new RegExp(`^${name}`) });
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const pickHint = () => screen.queryByText("설정에서 기본 AI 를 고르세요");
/** 내용 있는 alert 의 글자(첨부 칸의 늘 있는 빈 alert 영역은 뺀다). */
const alerts = () => screen.queryAllByRole("alert").flatMap((a) => (a.textContent ? [a.textContent] : []));
/** jobs.generate 로 보낸 요청의 provider. */
const sentProvider = async () => {
  await waitFor(() => expect(j.generate).toHaveBeenCalledTimes(1));
  return j.generate.mock.lastCall![0].provider;
};

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러와 overview 를 채운 뒤 폼을 띄운다. 제출은 onSubmit 과 화면의 요청 조립(useGenerateRun → jobs.generate) 둘 다로. */
async function renderForm(overview: AiOverview, onSubmit = vi.fn()) {
  vi.resetModules();
  m.get.mockResolvedValue(overview);
  const { loadAiOverview } = await import("../settings");
  const { GenerateForm } = await import("./GenerateForm");
  const { useGenerateRun } = await import("./JobArea");
  await loadAiOverview();
  function Wired() {
    const run = useGenerateRun(null);
    const submit: typeof run.submit = (input, attached) => {
      onSubmit(input, attached);
      run.submit(input, attached);
    };
    return <GenerateForm title="시안 생성" presetList={[PRESET]} presetError={null} onSubmit={submit} onOpenSettings={openSettings} />;
  }
  render(<Wired />);
  await userEvent.type(screen.getByLabelText("프롬프트"), "봄 세일");
  return onSubmit;
}

beforeEach(() => {
  m.get.mockReset();
  j.generate.mockReset().mockResolvedValue({ jobId: "j1", unsubscribe: vi.fn() });
  j.cancel.mockReset().mockResolvedValue(null);
  openSettings.mockReset();
});

describe("연결 칩(F5 입력)", () => {
  it("기본은 기본 AI(F22)이고 그대로 만들면 그 연결 id 와 설정값 choice", async () => {
    const onSubmit = await renderForm(OV);
    expect(connBtn()).toHaveTextContent("Claude 구독");
    expect(pickHint()).toBeNull();
    await userEvent.click(go());
    const choice = { provider: "claude", model: null, effort: null };
    expect(onSubmit.mock.calls).toEqual([[{ presetId: "p1", prompt: "봄 세일", count: 3, attachments: [], provider: "claude", choice }, []]]);
    expect(await sentProvider()).toBe("claude");
  });

  it("쓸 수 있는 연결을 고르면 제출 값에 그 id 와 그 연결의 설정값 choice", async () => {
    const onSubmit = await renderForm(OV);
    await userEvent.click(connBtn());
    await userEvent.click(connRow("Codex 구독"));
    await userEvent.click(go());
    expect(onSubmit.mock.calls[0][0]).toMatchObject({ provider: "codex", choice: { provider: "codex", model: null, effort: null } });
  });

  it("쓸 수 없는 연결은 메뉴에 회색·상태 글자로 보이고 골라지지 않는다", async () => {
    await renderForm(OV);
    await userEvent.click(connBtn());
    expect(connRow("Antigravity 구독")).toHaveAttribute("aria-disabled", "true");
    expect(connRow("Antigravity 구독")).toHaveTextContent("로그인 필요");
    await userEvent.click(connRow("Antigravity 구독"));
    expect(connBtn()).toHaveTextContent("Claude 구독");
    expect(alerts()).toEqual([]);
    expect(settingsButton()).toBeNull();
    expect(go()).toBeEnabled();
  });

  it("T22.3 연결도 기본 AI 도 없으면 칩 `기본 AI 없음` + 안내·설정 열기, 만들기 비활성", async () => {
    await renderForm(NONE);
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(go()).toBeDisabled();
    expect(pickHint()).toBeInTheDocument();
    await userEvent.click(settingsButton()!);
    expect(openSettings).toHaveBeenCalledTimes(1);
    await userEvent.click(connBtn());
    await userEvent.click(screen.getByRole("menuitem", { name: "모델 관리…" }));
    expect(openSettings).toHaveBeenCalledTimes(2);
  });
});

describe("T22.3 기본 AI 없음(자동 없음)", () => {
  it("옛 자동 대상만 있고 기본 AI 가 없으면 만들기 꺼짐·안내(오류 줄 아님)·설정 열기 → 모델 관리와 같은 콜백", async () => {
    await renderForm(AUTO_ONLY);
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(go()).toBeDisabled();
    expect(pickHint()).not.toHaveAttribute("role");
    expect(alerts()).toEqual([]);
    await userEvent.click(settingsButton()!);
    expect(openSettings).toHaveBeenCalledTimes(1);
    await userEvent.click(go());
    expect(j.generate).not.toHaveBeenCalled();
  });

  it("칩에서 연결을 직접 고르면 기본 AI 없이도 만들기가 켜지고 그 연결로 보낸다", async () => {
    await renderForm(AUTO_ONLY);
    await userEvent.click(connBtn());
    await userEvent.click(connRow("Codex 구독"));
    expect(go()).toBeEnabled();
    expect(pickHint()).toBeNull();
    expect(settingsButton()).toBeNull();
    await userEvent.click(go());
    expect(await sentProvider()).toBe("codex");
  });
});

describe("T22.4 기본 AI 를 지금 못 씀", () => {
  it("다른 연결로 바꾸지 않고 칩은 이름 + 상태 글자, 만들기 막고 E_PROVIDER_UNUSABLE·jobs 0회", async () => {
    const onSubmit = await renderForm({ ...CODEX_EXPIRED, default: "codex" });
    expect(connBtn()).toHaveTextContent("Codex 구독로그인 필요");
    expect(go()).toBeDisabled();
    expect(alerts()).toEqual([CODEX_UNUSABLE]);
    expect(settingsButton()).toBeInTheDocument();
    await userEvent.click(go());
    expect(onSubmit).not.toHaveBeenCalled();
    expect(j.generate).not.toHaveBeenCalled();
  });
});

describe("providerError", () => {
  it("첫 상태 확인 전에는 막지 않는다(백엔드가 최종 판정)", () => {
    expect(providerError(null, null)).toBeNull();
    expect(providerError(null, "codex")).toBeNull();
    expect(providerError({ ...NONE, connBadge: { ...NONE.connBadge, state: "checking" } }, null)).toBeNull();
  });

  it("고른 연결이 없으면 자동 대상이 있어도 E_NO_PROVIDER(F22). 고른 제공자는 사용 가능일 때만 통과", () => {
    expect(providerError(AUTO_ONLY, null)).toBe(NO_PROVIDER);
    expect(providerError(NONE, null)).toBe(NO_PROVIDER);
    expect(providerError(OV, "codex")).toBeNull();
    expect(providerError(CODEX_EXPIRED, "codex")).toBe(CODEX_UNUSABLE);
  });
});
