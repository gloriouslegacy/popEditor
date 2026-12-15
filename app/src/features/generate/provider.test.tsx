import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, presets, ProviderRowDto } from "../../ipc";
import { makeOverview, withConns } from "../../ipc/overview.testkit";
import { providerError } from "./generateDraft";

// resetModules 뒤에도 같은 모의 함수를 쓰도록 hoisted.
const m = vi.hoisted(() => ({ get: vi.fn() }));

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

// Claude·Codex 사용 가능, Gemini 는 사용 불가(로그인 안 됨). 기본 = Claude.
const OV = withConns(
  makeOverview({
    rows: [
      row("claude", "Claude"),
      row("codex", "ChatGPT/Codex"),
      row("agy", "Gemini/Antigravity", { login: "loggedOut", unusableReason: "loggedOut", dot: "gray" }),
    ],
  }),
);

const NONE: AiOverview = withConns({
  ...OV,
  rows: OV.rows.map((r) => ({ ...r, installed: false, login: "loggedOut", unusableReason: "notInstalled", dot: "gray" })),
  badge: "none",
  defaultProvider: null,
});

const CODEX_EXPIRED: AiOverview = withConns({
  ...OV,
  rows: OV.rows.map((r) => (r.id === "codex" ? { ...r, login: "expired", unusableReason: "expired", dot: "red" } : r)),
});

const PRESET: presets.PresetSummary = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" };
const NO_PROVIDER = "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다";
// 판정 문구는 연결 짧은 이름·구독 카드 상태 글자(백엔드 select 와 같음).
const CODEX_UNUSABLE = "E_PROVIDER_UNUSABLE: Codex를 사용할 수 없습니다: 로그인 필요";

const openSettings = vi.fn();
const settingsButton = () => screen.queryByRole("button", { name: "설정 열기" });
const chip = () => screen.getByTestId("connChip");
const pop = () => within(screen.getByRole("dialog", { name: "연결과 모델" }));
const headings = () => pop().getAllByRole("heading").map((h) => h.textContent);
const go = () => screen.getByRole("button", { name: "시안 만들기" });
/** 내용 있는 alert 의 글자(첨부 칸의 늘 있는 빈 alert 영역은 뺀다). */
const alerts = () => screen.queryAllByRole("alert").flatMap((a) => (a.textContent ? [a.textContent] : []));

/** AI 개요 저장소는 모듈 단위라 테스트마다 새로 불러와 overview 를 채운 뒤 폼을 띄운다. */
async function renderForm(overview: AiOverview, onSubmit = vi.fn()) {
  vi.resetModules();
  m.get.mockResolvedValue(overview);
  const { loadAiOverview } = await import("../settings");
  const { GenerateForm } = await import("./GenerateForm");
  await loadAiOverview();
  render(<GenerateForm title="시안 생성" presetList={[PRESET]} presetError={null} onSubmit={onSubmit} onOpenSettings={openSettings} />);
  await userEvent.type(screen.getByLabelText("프롬프트"), "봄 세일");
  return onSubmit;
}

beforeEach(() => {
  m.get.mockReset();
  openSettings.mockReset();
});

describe("연결 칩(F5 입력)", () => {
  it("기본은 자동(자동 대상 모델)이고 그대로 만들면 provider null·choice 없음", async () => {
    const onSubmit = await renderForm(OV);
    expect(chip()).toHaveTextContent("자동 · CLI 기본값");
    await userEvent.click(go());
    expect(onSubmit.mock.calls).toEqual([[{ presetId: "p1", prompt: "봄 세일", count: 3, attachments: [], provider: null }, []]]);
  });

  it("쓸 수 있는 연결을 고르면 제출 값에 그 id 와 그 연결의 설정값 choice", async () => {
    const onSubmit = await renderForm(OV);
    await userEvent.click(chip());
    await userEvent.click(within(pop().getByRole("group", { name: /^Codex/ })).getByRole("button", { name: "기본 모델 · CLI 기본값" }));
    await userEvent.click(go());
    expect(onSubmit.mock.calls[0][0]).toMatchObject({ provider: "codex", choice: { provider: "codex", model: null, effort: null } });
  });

  it("쓸 수 없는 연결은 팝업에 없다", async () => {
    await renderForm(OV);
    await userEvent.click(chip());
    expect(headings()).toEqual(["Claude구독", "Codex구독", "추론 강도"]);
    expect(alerts()).toEqual([]);
    expect(settingsButton()).toBeNull();
    expect(go()).toBeEnabled();
  });

  it("T5.7 쓸 수 있는 연결이 없으면 칩에 E_NO_PROVIDER(화면에 한 번) + 설정 열기, 만들기 비활성", async () => {
    await renderForm(NONE);
    const text = NO_PROVIDER.replace("E_NO_PROVIDER: ", "");
    expect(chip()).toHaveTextContent(text);
    expect(screen.getAllByText(new RegExp(text))).toHaveLength(1);
    expect(alerts()).toEqual([]);
    expect(go()).toBeDisabled();
    await userEvent.click(settingsButton()!);
    expect(openSettings).toHaveBeenCalledTimes(1);
    await userEvent.click(chip());
    await userEvent.click(pop().getByRole("button", { name: "모델 관리…" }));
    expect(openSettings).toHaveBeenCalledTimes(2);
  });
});

describe("providerError", () => {
  it("첫 상태 확인 전에는 막지 않는다(백엔드가 최종 판정)", () => {
    expect(providerError(null, null)).toBeNull();
    expect(providerError(null, "codex")).toBeNull();
    expect(providerError(withConns({ ...NONE, badge: "checking" }), null)).toBeNull();
  });

  it("자동은 기본 제공자가 있으면 통과, 없으면 E_NO_PROVIDER. 고른 제공자는 사용 가능일 때만 통과", () => {
    expect(providerError(OV, null)).toBeNull();
    expect(providerError(NONE, null)).toBe(NO_PROVIDER);
    expect(providerError(OV, "codex")).toBeNull();
    expect(providerError(CODEX_EXPIRED, "codex")).toBe(CODEX_UNUSABLE);
  });
});
