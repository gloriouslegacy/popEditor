import { describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../../ipc";
import { makeOverview, subConn } from "../../ipc/overview.testkit";
import { replaceOverview } from "./aiStore";
import { ConnBadge } from "./ConnBadge";

type Over = Partial<settings.AiOverview>;
type State = settings.AiOverview["connBadge"]["state"];

const key = (id: settings.KeyConnId, direct: boolean): settings.ConnRow =>
  subConn("claude", { id, group: "key", transport: "http", state: null, lamp: null, direct });
const badge = (state: State, over: Over = {}) => makeOverview({ connBadge: { state, dots: [] }, ...over });

const CODEX_ON = subConn("codex");
const CLAUDE_OUT = subConn("claude", { state: "loginNeeded", lamp: "yellow" });

/** 배지를 그리고 [버튼 글자, 점마다 [옆 글자, 색]]. */
function show(ov: settings.AiOverview, onClick = () => {}) {
  act(() => replaceOverview(ov));
  render(<ConnBadge onClick={onClick} />);
  const dots = screen
    .queryAllByTestId("connBadgeDot")
    .map((d) => [d.parentElement?.textContent, /green|red|gray|blue|yellow/.exec(d.className)?.[0]]);
  return [screen.getByRole("button").textContent, dots];
}

describe("ConnBadge 상태줄 배지 (T22.6)", () => {
  it("확인 중 → AI: 확인 중, 연결 점이 없으면 회색 점", () => {
    expect(show(badge("checking", { default: "codex", conns: [CLAUDE_OUT] }))).toEqual([
      "AI: 확인 중",
      [["AI: 확인 중", "gray"]],
    ]);
  });

  it("기본 AI 가 쓸 수 있음 → 기본 AI: 이름(상태 점·title 없음) + 연결된 것 점", () => {
    expect(show(badge("conn", { default: "codex", conns: [CLAUDE_OUT, CODEX_ON] }))).toEqual([
      "기본 AI: CodexCodex",
      [["Codex", "green"]],
    ]);
    expect(screen.getByText("기본 AI: Codex")).not.toHaveAttribute("title");
  });

  it("기본 AI 를 못 씀 → 이름은 그대로, 옆에 그 연결 상태 점 색 + title 상태 글자", () => {
    expect(show(badge("conn", { default: "claude", conns: [CLAUDE_OUT, CODEX_ON] }))).toEqual([
      "기본 AI: ClaudeCodex",
      [
        ["기본 AI: Claude", "yellow"],
        ["Codex", "green"],
      ],
    ]);
    expect(screen.getByText("기본 AI: Claude")).toHaveAttribute("title", "로그인 필요");
    expect(screen.getByRole("button")).toHaveAccessibleName(/^로그인 필요\s*기본 AI: Claude/);
  });

  it("못 쓰는 키 연결이 기본 AI → 짧은 이름 + 회색 점 + title API 키 없음", () => {
    expect(show(badge("none", { default: "openai", conns: [key("openai", false)] }))).toEqual([
      "기본 AI: OpenAI 키",
      [["기본 AI: OpenAI 키", "gray"]],
    ]);
    expect(screen.getByText("기본 AI: OpenAI 키")).toHaveAttribute("title", "API 키 없음");
  });

  it("기본 AI 없음 + 연결 있음 → 기본 AI 없음, 누르면 onClick(설정 AI 절)", async () => {
    const onClick = vi.fn();
    expect(show(badge("conn", { conns: [CLAUDE_OUT, CODEX_ON] }), onClick)).toEqual(["기본 AI 없음Codex", [["Codex", "green"]]]);
    await userEvent.click(screen.getByRole("button", { name: /^기본 AI 없음/ }));
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("기본 AI 도 연결도 없음(none) → 회색 점 + AI 연결 안 됨", () => {
    expect(show(badge("none", { conns: [CLAUDE_OUT, key("openai", false)] }))).toEqual([
      "AI 연결 안 됨",
      [["AI 연결 안 됨", "gray"]],
    ]);
  });

  it("연결된 것만 점·짧은 이름: 구독 connected·키 direct, 구독이 키보다 앞", () => {
    const conns = [key("anthropic", true), key("openai", false), CLAUDE_OUT, CODEX_ON, subConn("agy")];
    const [, dots] = show(badge("conn", { default: "codex", conns }));
    expect(dots).toEqual([
      ["Codex", "green"],
      ["Antigravity", "green"],
      ["Anthropic 키", "green"],
    ]);
  });
});
