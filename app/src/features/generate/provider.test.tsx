import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { AiOverview, presets, ProviderRowDto } from "../../ipc";
import { ProviderField } from "../settings";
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
const OV: AiOverview = {
  rows: [
    row("claude", "Claude"),
    row("codex", "ChatGPT/Codex"),
    row("agy", "Gemini/Antigravity", { login: "loggedOut", unusableReason: "loggedOut", dot: "gray" }),
  ],
  order: ["claude", "codex", "agy"],
  usage: { subUsage: true, usageDisplay: "used", usageFormat: "compact", usageHidden: [] },
  badge: "provider",
  defaultProvider: "claude",
  conns: [],
  modelsFailed: [],
};

const NONE: AiOverview = {
  ...OV,
  rows: OV.rows.map((r) => ({ ...r, installed: false, login: "loggedOut", unusableReason: "notInstalled", dot: "gray" })),
  badge: "none",
  defaultProvider: null,
};

const CODEX_EXPIRED: AiOverview = {
  ...OV,
  rows: OV.rows.map((r) => (r.id === "codex" ? { ...r, login: "expired", unusableReason: "expired", dot: "red" } : r)),
};

const PRESET: presets.PresetSummary = { id: "p1", name: "본관 1F 세로 DID", w: 1080, h: 1920, orientation: "portrait" };
const NO_PROVIDER = "E_NO_PROVIDER: 사용할 수 있는 AI 제공자가 없습니다";
const CODEX_UNUSABLE = "E_PROVIDER_UNUSABLE: ChatGPT/Codex를 사용할 수 없습니다: 로그인 만료";
const AGY_UNUSABLE = "E_PROVIDER_UNUSABLE: Gemini/Antigravity를 사용할 수 없습니다: 로그인 안 됨";

const openSettings = vi.fn();
const settingsButton = () => screen.queryByRole("button", { name: "설정 열기" });
const provider = () => screen.getByLabelText("제공자");
const go = () => screen.getByRole("button", { name: "시안 만들기" });
const option = (name: string) => screen.getByRole<HTMLOptionElement>("option", { name });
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

describe("제공자 선택(F5 입력)", () => {
  it("기본은 자동(기본 제공자 이름)이고 그대로 만들면 provider null", async () => {
    const onSubmit = await renderForm(OV);
    expect(provider()).toHaveValue("");
    expect(option("자동 (Claude)").selected).toBe(true);
    await userEvent.click(go());
    expect(onSubmit.mock.calls).toEqual([[{ presetId: "p1", prompt: "봄 세일", count: 3, attachments: [], provider: null }, []]]);
  });

  it("사용 가능한 제공자를 고르면 제출 값에 그 id", async () => {
    const onSubmit = await renderForm(OV);
    await userEvent.selectOptions(provider(), "codex");
    await userEvent.click(go());
    expect(onSubmit.mock.calls[0][0].provider).toBe("codex");
  });

  it("사용 불가 제공자는 상태 글자와 함께 고를 수 없다", async () => {
    await renderForm(OV);
    expect(option("Gemini/Antigravity (로그인 안 됨)").disabled).toBe(true);
    expect(option("Claude").disabled).toBe(false);
    expect(option("ChatGPT/Codex").disabled).toBe(false);
    expect(alerts()).toEqual([]);
    expect(settingsButton()).toBeNull();
    expect(go()).toBeEnabled();
  });

  it("T5.7 사용 가능한 제공자가 없으면 칸 아래 E_NO_PROVIDER + 설정 열기, 만들기 비활성", async () => {
    await renderForm(NONE);
    expect(option("자동").selected).toBe(true);
    expect(alerts()).toEqual([NO_PROVIDER]);
    expect(provider()).toHaveAttribute("aria-invalid", "true");
    expect(go()).toBeDisabled();
    await userEvent.click(settingsButton()!);
    expect(openSettings).toHaveBeenCalledTimes(1);
  });

  it("T5.11 고른 제공자가 사용 불가면 E_PROVIDER_UNUSABLE, 만들기 비활성(자동으로 바꾸지 않음)", async () => {
    const onSubmit = await renderForm(OV);
    // 고른 뒤 사용 불가가 된 상태: 비활성 option 이 고른 값으로 남는다.
    fireEvent.change(provider(), { target: { value: "agy" } });
    expect(provider()).toHaveValue("agy");
    expect(alerts()).toEqual([AGY_UNUSABLE]);
    expect(go()).toBeDisabled();
    await userEvent.click(settingsButton()!);
    expect(openSettings).toHaveBeenCalledTimes(1);
    await userEvent.selectOptions(provider(), "");
    expect(alerts()).toEqual([]);
    expect(settingsButton()).toBeNull();
    await userEvent.click(go());
    expect(onSubmit.mock.calls[0][0].provider).toBeNull();
  });
});

describe("ProviderField allowAuto", () => {
  const options = () => screen.getAllByRole<HTMLOptionElement>("option").map((o) => o.textContent);

  it("false 면 자동 항목이 없고 첫 사용 가능 제공자를 고를 수 있다", async () => {
    const onChange = vi.fn();
    render(<ProviderField overview={OV} value="codex" error={null} onChange={onChange} allowAuto={false} />);
    expect(options()).toEqual(["Claude", "ChatGPT/Codex", "Gemini/Antigravity (로그인 안 됨)"]);
    expect(option("Claude").disabled).toBe(false);
    await userEvent.selectOptions(provider(), "claude");
    expect(onChange).toHaveBeenCalledWith("claude");
  });

  it("기본값이면 자동(기본 제공자 이름)이 첫 항목", () => {
    render(<ProviderField overview={OV} value={null} error={null} onChange={vi.fn()} />);
    expect(options()).toEqual(["자동 (Claude)", "Claude", "ChatGPT/Codex", "Gemini/Antigravity (로그인 안 됨)"]);
    expect(option("자동 (Claude)").selected).toBe(true);
  });
});

describe("T5.11 화면: 개요가 바뀌어 고른 제공자가 사용 불가", () => {
  it("값은 그대로 두고 칸 아래에 상태 글자와 함께 E_PROVIDER_UNUSABLE", () => {
    const field = (ov: AiOverview) => (
      <ProviderField overview={ov} value="codex" error={providerError(ov, "codex")} onChange={vi.fn()} />
    );
    const { rerender } = render(field(OV));
    expect(alerts()).toEqual([]);
    rerender(field(CODEX_EXPIRED));
    expect(provider()).toHaveValue("codex");
    expect(alerts()).toEqual([CODEX_UNUSABLE]);
  });
});

describe("providerError", () => {
  it("첫 상태 확인 전에는 막지 않는다(백엔드가 최종 판정)", () => {
    expect(providerError(null, null)).toBeNull();
    expect(providerError(null, "codex")).toBeNull();
    expect(providerError({ ...NONE, badge: "checking" }, null)).toBeNull();
  });

  it("자동은 기본 제공자가 있으면 통과, 없으면 E_NO_PROVIDER. 고른 제공자는 사용 가능일 때만 통과", () => {
    expect(providerError(OV, null)).toBeNull();
    expect(providerError(NONE, null)).toBe(NO_PROVIDER);
    expect(providerError(OV, "codex")).toBeNull();
    expect(providerError(CODEX_EXPIRED, "codex")).toBe(CODEX_UNUSABLE);
  });
});
