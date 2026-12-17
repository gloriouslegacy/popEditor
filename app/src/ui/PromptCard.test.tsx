import { describe, expect, it, vi } from "vitest";
import { createRef, type ComponentProps } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { PromptCard } from "./PromptCard";

type Props = ComponentProps<typeof PromptCard>;

const setup = (props: Partial<Props> = {}) => {
  const onSend = vi.fn();
  const card = (more: Partial<Props>) => (
    <PromptCard
      aria-label="수정 요청"
      value="포스터"
      onChange={() => {}}
      onSend={onSend}
      sendLabel="보내기"
      canSend
      onStop={() => {}}
      stopLabel="취소"
      {...props}
      {...more}
    />
  );
  const { rerender } = render(card({}));
  return {
    onSend,
    box: screen.getByRole("textbox", { name: "수정 요청" }),
    rerender: (more: Partial<Props>) => rerender(card(more)),
  };
};

describe("PromptCard", () => {
  it("위·왼쪽 slot 과 글자 수 n/max 를 그린다", () => {
    setup({ top: <span>스킬 칩</span>, left: <button>첨부</button>, max: 1000 });
    expect(screen.getByText("스킬 칩")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "첨부" })).toBeInTheDocument();
    expect(screen.getByText("3/1000")).toBeInTheDocument();
  });

  it("max 가 없으면 글자 수를 그리지 않는다", () => {
    setup();
    expect(screen.queryByText(/\/\d+$/)).toBeNull();
  });

  it("ref 와 textarea props 를 넘긴다", () => {
    const ref = createRef<HTMLTextAreaElement>();
    const { box } = setup({ ref, placeholder: "어디를 고칠까요?", "aria-expanded": false });
    expect(ref.current).toBe(box);
    expect(box).toHaveAttribute("placeholder", "어디를 고칠까요?");
    expect(box).toHaveAttribute("aria-expanded", "false");
  });

  it("보내기 단추를 누르면 onSend", async () => {
    const { onSend } = setup();
    await userEvent.click(screen.getByRole("button", { name: "보내기" }));
    expect(onSend).toHaveBeenCalledOnce();
  });

  it("busy 면 같은 자리가 멈춤 단추(stopLabel)로 바뀐다", async () => {
    const onStop = vi.fn();
    const { onSend } = setup({ busy: true, onStop, canSend: false });
    expect(screen.queryByRole("button", { name: "보내기" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "취소" }));
    expect(onStop).toHaveBeenCalledOnce();
    expect(onSend).not.toHaveBeenCalled();
  });

  it("busy 로 바뀌어도 단추 포커스가 멈춤 단추에 그대로 남는다", () => {
    const { rerender } = setup();
    screen.getByRole("button", { name: "보내기" }).focus();
    rerender({ busy: true });
    expect(screen.getByRole("button", { name: "취소" })).toHaveFocus();
  });

  it("actionRef 는 오른쪽 보내기·멈춤 단추를 가리킨다", () => {
    const actionRef = createRef<HTMLButtonElement>();
    setup({ actionRef, left: <button>첨부</button> });
    expect(actionRef.current).toBe(screen.getByRole("button", { name: "보내기" }));
  });

  it("canSend 가 거짓이면 단추가 꺼지고 Enter 는 보내지도 줄바꿈하지도 않는다", () => {
    const { onSend, box } = setup({ canSend: false });
    expect(screen.getByRole("button", { name: "보내기" })).toBeDisabled();
    expect(fireEvent.keyDown(box, { key: "Enter" })).toBe(false);
    expect(onSend).not.toHaveBeenCalled();
  });

  it("Enter 는 보내고 줄바꿈을 막는다", () => {
    const { onSend, box } = setup();
    expect(fireEvent.keyDown(box, { key: "Enter" })).toBe(false);
    expect(onSend).toHaveBeenCalledOnce();
  });

  it("Shift+Enter 는 보내지 않고 줄바꿈을 그대로 둔다", () => {
    const { onSend, box } = setup();
    expect(fireEvent.keyDown(box, { key: "Enter", shiftKey: true })).toBe(true);
    expect(onSend).not.toHaveBeenCalled();
  });

  it("한글 조합 중 Enter 는 무시한다", () => {
    const { onSend, box } = setup();
    expect(fireEvent.keyDown(box, { key: "Enter", isComposing: true })).toBe(true);
    expect(fireEvent.keyDown(box, { key: "Enter", keyCode: 229 })).toBe(true);
    expect(onSend).not.toHaveBeenCalled();
  });

  it("넘겨받은 onKeyDown 이 먼저 불리고 preventDefault 하면 보내지 않는다", () => {
    const onKeyDown = vi.fn((e: { preventDefault: () => void }) => e.preventDefault());
    const { onSend, box } = setup({ onKeyDown });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onKeyDown).toHaveBeenCalledOnce();
    expect(onSend).not.toHaveBeenCalled();
  });

  it("busy 면 Enter 는 보내지도 줄바꿈하지도 않는다", () => {
    const { onSend, box } = setup({ busy: true });
    expect(fireEvent.keyDown(box, { key: "Enter" })).toBe(false);
    expect(onSend).not.toHaveBeenCalled();
  });
});
