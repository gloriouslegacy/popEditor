import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import type { settings } from "../../../ipc";
import { makeOverview } from "../../../ipc/overview.testkit";
import { replaceOverview } from "../aiStore";
import { ConnChip, type ConnValue } from "../index";

// 모델 목록 새로 고침은 끝나지 않게 둔다(다시 읽기 없음 — 다른 시험의 개요를 바꾸지 않음).
const refreshModels = vi.hoisted(() => vi.fn<(id: string) => Promise<settings.AiOverview>>(() => new Promise(() => {})));
vi.mock("../../../ipc", async (importOriginal) => {
  const ipc = await importOriginal<typeof import("../../../ipc")>();
  return { ...ipc, settings: { ...ipc.settings, refreshModels } };
});

type Row = settings.ConnRow;

const conn = (id: settings.ConnId, group: Row["group"], over: Partial<Row> = {}): Row => ({
  id,
  group,
  transport: group === "sub" ? "cli" : "http",
  state: group === "sub" ? "connected" : null,
  lamp: group === "sub" ? "green" : null,
  auto: group === "sub",
  direct: true,
  keyLast4: group === "key" ? "abcd" : null,
  keyLocked: false,
  imageInput: true,
  choice: { model: null, cliDefault: true, effort: null, models: [], efforts: [] },
  ...over,
});

const off = { auto: false, direct: false };

// 우선순위 codex → claude → agy. 못 씀: agy(쓰지 않음)·google(키 없음).
const CONNS: Row[] = [
  conn("claude", "sub", { choice: { model: null, cliDefault: true, effort: "high", models: ["claude-opus-5-5", "claude-sonnet-5-5"], efforts: ["high", "max"] } }),
  conn("codex", "sub"),
  conn("agy", "sub", { ...off, state: "disabled", lamp: "gray" }),
  conn("anthropic", "key", { choice: { model: "claude-sonnet-5-5", cliDefault: true, effort: null, models: ["claude-sonnet-5-5"], efforts: [] } }),
  conn("openai", "key"),
  conn("google", "key", { ...off, keyLast4: null }),
  conn("openrouter", "free"),
];
const OV = makeOverview({ conns: CONNS, order: ["codex", "claude", "agy"], disabled: ["agy"], auto: "codex" });
const ANTHROPIC_OFF = makeOverview({ conns: CONNS.map((c) => (c.id === "anthropic" ? { ...c, ...off } : c)), auto: "codex" });
const CHECKING = makeOverview({ conns: [], auto: null, connBadge: { state: "checking", dots: [] } });

type Opts = { value?: ConnValue | null; last?: string | null };

function setup(ov: settings.AiOverview, { value = null, last = null }: Opts = {}) {
  act(() => replaceOverview(ov));
  const onChange = vi.fn();
  const onManage = vi.fn();
  function Host() {
    const [v, setV] = useState(value);
    return (
      <>
        <input aria-label="바깥" />
        <ConnChip
          value={v}
          lastProvider={last}
          onManage={onManage}
          onChange={(n) => {
            onChange(n);
            setV(n);
          }}
        />
      </>
    );
  }
  render(<Host />);
  return { onChange, onManage, chip: screen.getByTestId("connChip"), user: userEvent.setup() };
}

const pop = () => screen.getByRole("dialog", { name: "연결과 모델" });
const heads = () => within(pop()).getAllByRole("heading").map((h) => h.textContent);
const efforts = () => within(within(pop()).getByRole("group", { name: "추론 강도" })).getAllByRole("button").map((b) => b.textContent);
const block = (name: string) => within(pop()).getByRole("group", { name });

afterEach(cleanup);

describe("ConnChip·ConnPopover (T12.12 화면)", () => {
  it("쓸 수 없는 연결은 안 보이고 묶음은 구독(우선순위 순) → API 키 → 무료, 맨 위 자동 줄", async () => {
    const { chip, user } = setup(OV);
    expect(chip).toHaveTextContent("자동 · CLI 기본값");
    await user.click(chip);
    expect(heads()).toEqual(["Codex구독", "Claude구독", "AnthropicAPI 키", "OpenAIAPI 키", "OpenRouter무료", "추론 강도"]);
    expect(within(pop()).queryByText(/Antigravity/)).toBeNull();
    expect(within(pop()).queryByText(/Google/)).toBeNull();
    const rows = within(pop()).getAllByRole("button", { pressed: true });
    expect(rows[0]).toHaveTextContent("자동 · Codex · CLI 기본값");
    expect(within(block("Claude구독")).getAllByRole("button").map((b) => b.textContent)).toEqual([
      "기본 모델 · CLI 기본값",
      "claude-opus-5-5",
      "claude-sonnet-5-5",
    ]);
  });

  it("모델 짧은 이름: 이름표 있는 모델은 칩·팝업에 짧은 이름 + 회색 ID, 없는 모델(조회)은 ID 만", async () => {
    const shorts = { "claude-opus-5-5": "Opus", "claude-sonnet-5-5": "Sonnet" };
    const named = CONNS.map((c) => (c.id === "claude" || c.id === "anthropic" ? { ...c, choice: { ...c.choice, models: [...c.choice.models, "my-tuned"], shorts } } : c));
    const { chip, user } = setup(makeOverview({ ...OV, conns: named }), { value: { pick: "anthropic", model: null, effort: null } });
    expect(chip).toHaveTextContent("Anthropic 키 · Sonnet");
    await user.click(chip);
    const claude = block("Claude구독");
    expect(within(claude).getAllByRole("button").map((b) => b.textContent)).toEqual([
      "기본 모델 · CLI 기본값",
      "Opus claude-opus-5-5",
      "Sonnet claude-sonnet-5-5",
      "my-tuned",
    ]);
    expect(within(block("AnthropicAPI 키")).getByRole("button", { name: "기본 모델 · Sonnet" })).toBeInTheDocument();
    expect(within(claude).getByText("claude-opus-5-5").className).toMatch(/modelId/);
    expect(within(claude).queryByText("my-tuned", { selector: "small" })).toBeNull();
    await user.click(within(claude).getByRole("button", { name: "Opus claude-opus-5-5" }));
    expect(chip).toHaveTextContent("Claude · Opus");
    await user.click(chip);
    await user.click(within(block("Claude구독")).getByRole("button", { name: "my-tuned" }));
    expect(chip).toHaveTextContent("Claude · my-tuned");
  });

  it("자동 대상이 없으면 자동 줄이 없다", async () => {
    const { chip, user } = setup(makeOverview({ conns: CONNS, auto: null }), { last: "openai" });
    expect(chip).toHaveTextContent("OpenAI 키");
    await user.click(chip);
    expect(within(pop()).queryByText(/^자동/)).toBeNull();
  });

  it("고르면 onChange 값(연결·모델·강도), 강도 버튼은 그 연결이 지원하는 것만", async () => {
    const { chip, user, onChange } = setup(OV);
    await user.click(chip);
    expect(efforts()).toEqual(["기본"]);
    await user.click(within(block("Claude구독")).getByRole("button", { name: "claude-opus-5-5" }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: "claude-opus-5-5", effort: null });
    await user.click(chip);
    expect(efforts()).toEqual(["기본", "높음", "최대"]);
    await user.click(screen.getByRole("button", { name: "최대" }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: "claude-opus-5-5", effort: "max" });
    expect(screen.getByRole("button", { name: "최대" })).toHaveAttribute("aria-pressed", "true");
    expect(chip).toHaveTextContent("Claude · claude-opus-5-5");
    await user.click(within(block("AnthropicAPI 키")).getByRole("button", { name: "기본 모델 · claude-sonnet-5-5" }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "anthropic", model: null, effort: null });
    await user.click(chip);
    expect(efforts()).toEqual(["기본"]);
    expect(chip).toHaveTextContent("Anthropic 키 · claude-sonnet-5-5");
  });

  it("안내 문구: 늘 이번 요청만, API 키는 요금, OpenRouter 는 무료 한도", async () => {
    const { chip, user } = setup(OV);
    await user.click(chip);
    const notes = () => within(pop()).getByText("이번 요청에만 적용됩니다.").parentElement?.textContent;
    expect(notes()).toBe("이번 요청에만 적용됩니다.");
    await user.click(within(block("OpenAIAPI 키")).getByRole("button"));
    await user.click(chip);
    expect(notes()).toBe("사용한 만큼 요금이 나갑니다.이번 요청에만 적용됩니다.");
    await user.click(within(block("OpenRouter무료")).getByRole("button"));
    await user.click(chip);
    expect(notes()).toBe("무료 모델은 느리거나 하루 한도가 있습니다.이번 요청에만 적용됩니다.");
  });

  it("팝업 닫힘: 자동·모델 줄(클릭·Enter)은 고르면 닫히고 칩으로 포커스, 강도 버튼은 열린 채, Esc 는 닫힘", async () => {
    const { chip, user, onChange } = setup(OV);
    await user.click(chip);
    await user.click(within(block("Claude구독")).getByRole("button", { name: "claude-sonnet-5-5" }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: "claude-sonnet-5-5", effort: null });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
    expect(chip).toHaveTextContent("Claude · claude-sonnet-5-5");
    await user.click(chip);
    within(block("Claude구독")).getByRole("button", { name: "기본 모델 · CLI 기본값" }).focus();
    await user.keyboard("{Enter}");
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: null, effort: null });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
    await user.click(chip);
    await user.click(screen.getByRole("button", { name: "높음" }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: null, effort: "high" });
    expect(pop()).toBeInTheDocument();
    await user.click(within(pop()).getByRole("button", { name: /^자동/ }));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "auto", model: null, effort: null });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
    await user.click(chip);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
  });

  it("`모델 관리…` → 부른 쪽 콜백, 팝업 닫고 칩으로 포커스", async () => {
    const { chip, user, onManage } = setup(OV);
    await user.click(chip);
    await user.click(screen.getByRole("button", { name: "모델 관리…" }));
    expect(onManage).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
  });

  it("확인 중이면 칩에 확인 중(E_NO_PROVIDER 아님), 확인이 끝나면 기본값을 다시 계산", () => {
    const { chip, onChange } = setup(CHECKING);
    expect(chip).toHaveTextContent("확인 중…");
    expect(chip).toBeDisabled();
    expect(onChange).not.toHaveBeenCalled();
    act(() => replaceOverview(OV));
    expect(onChange).toHaveBeenLastCalledWith({ pick: "auto", model: null, effort: null });
    expect(chip).toHaveTextContent("자동 · CLI 기본값");
  });

  it("개요가 바뀌어 고른 모델·강도가 그 연결 목록에 없으면 기본(null)으로 한 번만 되돌린다", () => {
    const { chip, onChange } = setup(OV, { value: { pick: "claude", model: "claude-opus-5-5", effort: "max" } });
    expect(onChange).not.toHaveBeenCalled();
    const choice = { model: null, cliDefault: true, effort: null, models: ["claude-sonnet-5-5"], efforts: ["high" as const] };
    act(() => replaceOverview(makeOverview({ ...OV, conns: CONNS.map((c) => (c.id === "claude" ? { ...c, choice } : c)) })));
    expect(onChange).toHaveBeenCalledOnce();
    expect(onChange).toHaveBeenLastCalledWith({ pick: "claude", model: null, effort: null });
    expect(chip).toHaveTextContent("Claude · CLI 기본값");
  });

  it("T7.9 값이 없을 때 기본값: 마지막 사용 연결이 쓸 수 있으면 그것 → 못 쓰면 자동 → 없으면 E_NO_PROVIDER", () => {
    expect(setup(OV, { last: "anthropic" }).onChange).toHaveBeenLastCalledWith({ pick: "anthropic", model: null, effort: null });
    cleanup();
    expect(setup(ANTHROPIC_OFF, { last: "anthropic" }).onChange).toHaveBeenLastCalledWith({ pick: "auto", model: null, effort: null });
    cleanup();
    const { chip, onChange } = setup(makeOverview({ conns: CONNS.map((c) => ({ ...c, ...off })), auto: null }), { last: "anthropic" });
    expect(onChange).not.toHaveBeenCalled();
    expect(chip).toHaveTextContent("사용할 수 있는 AI 제공자가 없습니다");
  });

  it("T5.11 고른 연결을 못 쓰게 돼도 칩은 그 연결을 유지한다(자동 전환 없음)", () => {
    const { chip, onChange } = setup(OV, { value: { pick: "anthropic", model: null, effort: null } });
    act(() => replaceOverview(ANTHROPIC_OFF));
    expect(onChange).not.toHaveBeenCalled();
    expect(chip).toHaveTextContent("Anthropic 키 · claude-sonnet-5-5");
  });

  it("접근성: aria-expanded·dialog 이름, 화살표 이동, Esc 닫고 포커스 복귀, 바깥 클릭 닫기", async () => {
    const { chip, user } = setup(OV);
    expect(chip).toHaveAttribute("aria-expanded", "false");
    expect(chip).toHaveAccessibleName("연결과 모델: 자동 · CLI 기본값");
    await user.click(chip);
    expect(chip).toHaveAttribute("aria-expanded", "true");
    expect(chip).toHaveAttribute("aria-controls", pop().id);
    expect(within(pop()).getByRole("button", { name: /^자동/ })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(within(block("Codex구독")).getByRole("button")).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("button", { name: "모델 관리…" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(chip).toHaveFocus();
    await user.click(chip);
    const outside = screen.getByLabelText("바깥");
    fireEvent.mouseDown(outside);
    outside.focus();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(outside).toHaveFocus();
  });

  it("팝업을 열면 목록을 읽는 direct 연결(HTTP·codex)만 새로 고침 한 번·claude 0회, 진행 중이면 다시 열어도 부르지 않음 (F2 2026-12-16)", async () => {
    vi.resetModules();
    const store = await import("../aiStore");
    const { ConnChip: Chip } = await import("../index");
    act(() => store.replaceOverview(OV));
    render(<Chip value={null} lastProvider={null} onManage={vi.fn()} onChange={vi.fn()} />);
    const user = userEvent.setup();
    const chip = screen.getByTestId("connChip");
    expect(refreshModels).not.toHaveBeenCalled();
    await user.click(chip);
    expect(refreshModels.mock.calls.map(([id]) => id)).toEqual(["codex", "anthropic", "openai", "openrouter"]);
    await user.click(chip);
    await user.click(chip);
    expect(pop()).toBeInTheDocument();
    expect(refreshModels).toHaveBeenCalledTimes(4);
  });

  it("강도 버튼에 포커스가 있으면 위·아래 화살표로 줄을 옮기지 않는다", async () => {
    const { chip, user } = setup(OV);
    await user.click(chip);
    const level = screen.getByRole("button", { name: "기본" });
    await user.click(level);
    await user.keyboard("{ArrowDown}");
    expect(level).toHaveFocus();
    await user.keyboard("{ArrowUp}");
    expect(level).toHaveFocus();
  });
});
