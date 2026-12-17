import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import type { settings } from "../../../ipc";
import { CLAUDE_CHOICE, makeOverview, subConn } from "../../../ipc/overview.testkit";
import { replaceOverview } from "../aiStore";
import { AiPick, type ConnValue } from "../index";
import { fitValue } from "./connChoice";

const refreshModels = vi.hoisted(() => vi.fn(async () => {}));
vi.mock("../aiStore", async (importOriginal) => ({ ...(await importOriginal<typeof import("../aiStore")>()), refreshModels }));

type Row = settings.ConnRow;

// claude: Sonnet·높음 설정값, Haiku 는 낮음·보통만. codex: http 처럼 model null = 첫 모델. agy 는 로그인 필요(못 씀).
const CLAUDE = subConn("claude", { choice: { ...CLAUDE_CHOICE, effortsByModel: { ...CLAUDE_CHOICE.effortsByModel, "claude-haiku-5-5": ["low", "medium"] } } });
const CODEX = subConn("codex", {
  choice: { model: null, cliDefault: false, effort: "medium", models: ["gpt-a", "gpt-b"], efforts: ["low", "medium", "high"], shorts: { "gpt-a": "A" } },
});
const AGY = subConn("agy", { state: "loginNeeded" });
const CONNS: Row[] = [CLAUDE, CODEX, AGY];
const OV = makeOverview({ conns: CONNS, default: "claude" });
const NO_DEFAULT = makeOverview({ conns: CONNS });

const v = (pick: ConnValue["pick"], model: string | null = null, effort: settings.Effort | null = null): ConnValue => ({ pick, model, effort });

describe("fitValue (T12.20 대체·F22)", () => {
  it.each<[string, settings.AiOverview, ConnValue | null, "generate" | "editor", settings.ConnId | null, ConnValue | null]>([
    ["생성 값 없음 → 기본 AI", OV, null, "generate", "codex", v("claude")],
    ["편집기 값 없음 → 마지막 연결", OV, null, "editor", "codex", v("codex")],
    ["편집기 마지막 연결을 못 씀 → 기본 AI", OV, null, "editor", "agy", v("claude")],
    ["기본 AI 없음 → null", NO_DEFAULT, null, "generate", null, null],
    ["사라진 모델 → null, 강도는 그 연결 설정값 모델 기준으로 남음", OV, v("claude", "gone", "max"), "generate", null, v("claude", null, "max")],
    ["그 모델이 지원하지 않는 강도 → null", OV, v("claude", "claude-haiku-5-5", "high"), "generate", null, v("claude", "claude-haiku-5-5")],
    ["연결 강도 목록에 없는 강도 → null", OV, v("codex", null, "max"), "generate", null, v("codex")],
  ])("%s", (_, ov, value, place, last, want) => {
    expect(fitValue(ov, value, place, last)).toEqual(want);
  });

  it("값이 있으면 처음 값으로 바꾸지 않고, 그대로면 같은 객체(못 쓰는 연결도 유지)", () => {
    for (const value of [v("agy"), v("codex", "gpt-b", "low"), v("claude", null, "high")]) {
      expect(fitValue(OV, value, "editor", "codex")).toBe(value);
    }
  });
});

type Opts = { value?: ConnValue | null; place?: "generate" | "editor"; last?: settings.ConnId | null; disabled?: boolean };

function setup(ov: settings.AiOverview, { value = null, place = "generate", last = null, disabled }: Opts = {}) {
  act(() => replaceOverview(ov));
  const onChange = vi.fn();
  const onManage = vi.fn();
  function Host() {
    const [val, setVal] = useState(value);
    const change = (n: ConnValue | null) => {
      onChange(n);
      setVal(n);
    };
    return (
      <>
        <input aria-label="바깥" />
        <AiPick value={val} onChange={change} place={place} lastProvider={last} onManage={onManage} disabled={disabled} />
      </>
    );
  }
  render(<Host />);
  return { onChange, onManage, user: userEvent.setup() };
}

const connBtn = () => screen.getByRole("button", { name: /^연결:/ });
const modelBtn = () => screen.queryByRole("button", { name: /^모델·추론 강도:/ });

describe("AiPick 처음 값 (F22)", () => {
  it("생성 = 기본 AI, 모델 단추는 설정값 모델 짧은 이름 + 강도", () => {
    const { onChange } = setup(OV, { last: "codex" });
    expect(onChange).toHaveBeenLastCalledWith(v("claude"));
    expect(connBtn()).toHaveTextContent("Claude 구독");
    expect(modelBtn()).toHaveTextContent("Sonnet높음");
  });

  it("편집기 = 마지막 연결(http null 모델은 첫 모델 짧은 이름), 못 쓰면 기본 AI", () => {
    setup(OV, { place: "editor", last: "codex" });
    expect(connBtn()).toHaveTextContent("Codex 구독");
    expect(modelBtn()).toHaveTextContent("A보통");
  });

  it("편집기 마지막 연결을 못 쓰면 기본 AI", () => {
    const { onChange } = setup(OV, { place: "editor", last: "agy" });
    expect(onChange).toHaveBeenLastCalledWith(v("claude"));
  });

  it("기본 AI 없음: 글자 `기본 AI 없음`, 값 null 유지, 모델 단추 없음", () => {
    const { onChange } = setup(NO_DEFAULT);
    expect(connBtn()).toHaveTextContent("기본 AI 없음");
    expect(onChange).not.toHaveBeenCalled();
    expect(modelBtn()).toBeNull();
  });

  it("못 쓰는 연결이 값이면 이름 + 상태 글자, 바꾸지 않음", () => {
    const { onChange } = setup(OV, { value: v("agy") });
    expect(connBtn()).toHaveTextContent("Antigravity 구독로그인 필요");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("확인 중이면 `확인 중…` 꺼짐, 값 계산 안 함", () => {
    const { onChange } = setup(makeOverview({ conns: CONNS, default: "claude", connBadge: { state: "checking", dots: [] } }));
    expect(connBtn()).toHaveTextContent("확인 중…");
    expect(connBtn()).toBeDisabled();
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe("AiPick 메뉴", () => {
  it("연결 메뉴: 열 때 목록 새로 고침, 다른 연결을 고르면 모델·강도 null, 닫히고 단추로 포커스", async () => {
    const { onChange, user } = setup(OV, { value: v("claude", "claude-opus-5-5", "max") });
    refreshModels.mockClear();
    await user.click(connBtn());
    expect(connBtn()).toHaveAttribute("aria-expanded", "true");
    expect(connBtn()).toHaveAttribute("aria-haspopup", "menu");
    expect(refreshModels).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("menuitemradio", { name: /Codex 구독/ }));
    expect(onChange).toHaveBeenLastCalledWith(v("codex"));
    expect(screen.queryByRole("menu")).toBeNull();
    expect(connBtn()).toHaveFocus();
    expect(connBtn()).toHaveAttribute("aria-expanded", "false");
  });

  it("연결 메뉴 `모델 관리…` 는 닫고 onManage", async () => {
    const { onManage, user } = setup(OV);
    await user.click(connBtn());
    await user.click(screen.getByRole("menuitem", { name: "모델 관리…" }));
    expect(onManage).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("모델 메뉴에서 고르면 onChange 에 연결·모델·맞춘 강도", async () => {
    const { onChange, user } = setup(OV, { value: v("claude", null, "high") });
    await user.click(modelBtn()!);
    expect(screen.getByRole("menu", { name: "모델·추론 강도" })).toBeInTheDocument();
    await user.click(screen.getByRole("menuitemradio", { name: "Haiku" }));
    expect(onChange).toHaveBeenLastCalledWith(v("claude", "claude-haiku-5-5", "medium"));
    expect(modelBtn()).toHaveTextContent("Haiku보통");
    expect(modelBtn()).toHaveFocus();
  });

  it("Esc 로 닫고 단추로 포커스", async () => {
    const { user } = setup(OV);
    await user.click(modelBtn()!);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    expect(modelBtn()).toHaveFocus();
  });

  it("바깥 클릭으로 닫힘", async () => {
    const { user } = setup(OV);
    await user.click(connBtn());
    fireEvent.mouseDown(screen.getByLabelText("바깥"));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("Tab 으로 메뉴를 벗어나면 닫히고 단추 다음으로", async () => {
    const { user } = setup(OV);
    await user.click(connBtn());
    await user.tab();
    expect(screen.queryByRole("menu")).toBeNull();
    expect(modelBtn()).toHaveFocus();
  });

  it("한 메뉴만 열림, 같은 단추를 다시 누르면 닫힘", async () => {
    const { user } = setup(OV);
    await user.click(connBtn());
    await user.click(modelBtn()!);
    expect(screen.getAllByRole("menu")).toHaveLength(1);
    expect(connBtn()).toHaveAttribute("aria-expanded", "false");
    await user.click(modelBtn()!);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("disabled 면 두 단추 꺼짐", () => {
    setup(OV, { disabled: true });
    expect(connBtn()).toBeDisabled();
    expect(modelBtn()).toBeDisabled();
  });
});
