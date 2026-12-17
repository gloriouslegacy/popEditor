import { describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { settings } from "../../../ipc";
import { makeOverview, subConn } from "../../../ipc/overview.testkit";
import { ConnMenu } from "./ConnMenu";

type Row = settings.ConnRow;

const keyConn = (id: settings.ConnId, group: Row["group"], over: Partial<Row> = {}): Row => ({
  ...subConn("claude"),
  id,
  group,
  transport: "http",
  state: null,
  lamp: null,
  keyLast4: group === "key" ? "abcd" : null,
  ...over,
});

// 못 씀: agy(로그인 필요)·google(키 없음). 고른 값은 codex.
const OV = makeOverview({
  conns: [
    subConn("claude"),
    subConn("codex"),
    subConn("agy", { state: "loginNeeded" }),
    keyConn("anthropic", "key"),
    keyConn("openai", "key"),
    keyConn("google", "key", { direct: false, keyLast4: null }),
    keyConn("openrouter", "free"),
  ],
});

function setup(value: settings.ConnId | null = "codex") {
  const fn = { onPick: vi.fn(), onManage: vi.fn(), onClose: vi.fn() };
  render(<ConnMenu ov={OV} value={value} {...fn} />);
  return fn;
}

const radio = (name: RegExp) => screen.getByRole("menuitemradio", { name });

describe("ConnMenu (T21.9)", () => {
  it("묶음 제목 3개 아래 7종 모두 긴 이름, 표 순서", () => {
    setup();
    expect(screen.getAllByRole("group").map((g) => within(g).getAllByRole("menuitemradio").length)).toEqual([3, 3, 1]);
    expect(screen.getByRole("group", { name: "구독" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "API 키" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "무료" })).toBeInTheDocument();
    expect(screen.getAllByRole("menuitemradio").map((b) => b.textContent)).toEqual([
      "Claude 구독",
      "Codex 구독",
      "Antigravity 구독로그인 필요",
      "Anthropic API 키",
      "OpenAI API 키",
      "Google API 키API 키 없음",
      "OpenRouter 무료",
    ]);
  });

  it("못 쓰는 연결만 aria-disabled 와 상태 글자", () => {
    setup();
    expect(radio(/Antigravity/)).toHaveAttribute("aria-disabled", "true");
    expect(radio(/Google/)).toHaveAttribute("aria-disabled", "true");
    for (const name of [/Claude/, /Codex/, /Anthropic/, /OpenAI/, /OpenRouter/]) expect(radio(name)).not.toHaveAttribute("aria-disabled");
  });

  it("고른 연결만 ✓(aria-checked), 못 쓰는 기본 AI 도 ✓", () => {
    setup();
    expect(screen.getAllByRole("menuitemradio", { checked: true })).toEqual([radio(/Codex/)]);
    cleanup();
    setup("agy");
    expect(screen.getAllByRole("menuitemradio", { checked: true })).toEqual([radio(/Antigravity/)]);
  });

  it("쓸 수 있는 줄을 누르면 닫고 고름, 못 쓰는 줄은 아무것도 안 함", async () => {
    const fn = setup();
    await userEvent.click(radio(/Google/));
    await userEvent.click(radio(/Antigravity/));
    expect(fn.onPick).not.toHaveBeenCalled();
    expect(fn.onClose).not.toHaveBeenCalled();
    await userEvent.click(radio(/OpenRouter/));
    expect(fn.onPick).toHaveBeenCalledExactlyOnceWith("openrouter");
    expect(fn.onClose).toHaveBeenCalledOnce();
  });

  it("맨 아래 `모델 관리…` → onManage", async () => {
    const fn = setup();
    const items = screen.getAllByRole("menuitem");
    expect(items.map((b) => b.textContent)).toEqual(["모델 관리…"]);
    await userEvent.click(items[0]);
    expect(fn.onManage).toHaveBeenCalledOnce();
    expect(fn.onClose).toHaveBeenCalledOnce();
    expect(fn.onPick).not.toHaveBeenCalled();
  });

  it("키보드: 열면 고른 줄, ↑↓ 순환(못 쓰는 줄·모델 관리 포함), Enter 고름, 못 쓰는 줄 Enter 는 무시, Esc 닫기", async () => {
    const fn = setup();
    expect(radio(/Codex/)).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(radio(/Antigravity/)).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(fn.onPick).not.toHaveBeenCalled();
    await userEvent.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("menuitem")).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(radio(/Claude/)).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(fn.onPick).toHaveBeenCalledExactlyOnceWith("claude");
    const outer = vi.fn();
    document.addEventListener("keydown", outer);
    fireEvent.keyDown(radio(/Claude/), { key: "Escape" });
    document.removeEventListener("keydown", outer);
    expect(fn.onClose).toHaveBeenCalledTimes(2);
    expect(outer).not.toHaveBeenCalled();
  });

  it("고른 값이 없으면 첫 줄로 포커스", () => {
    setup(null);
    expect(screen.queryAllByRole("menuitemradio", { checked: true })).toEqual([]);
    expect(radio(/Claude/)).toHaveFocus();
  });
});

describe("ConnMenu 자동 줄 없음 (T22.2)", () => {
  it("메뉴 항목은 연결 7개와 `모델 관리…` 뿐, `자동` 글자 없음", () => {
    setup();
    expect(screen.getAllByRole("menuitemradio")).toHaveLength(7);
    expect(screen.getAllByRole("menuitem")).toHaveLength(1);
    expect(screen.getByRole("menu", { name: "연결" })).not.toHaveTextContent("자동");
  });
});
