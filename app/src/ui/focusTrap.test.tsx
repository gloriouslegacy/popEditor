import { describe, expect, it, vi } from "vitest";
import { useRef, useState, type ReactNode } from "react";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useFocusTrap } from "./focusTrap";

function Win({ name, onEscape, children }: { name: string; onEscape: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const onKeyDown = useFocusTrap(ref, onEscape);
  return (
    <div ref={ref} role="dialog" aria-label={name} onKeyDown={onKeyDown}>
      {children}
    </div>
  );
}

/** 바깥 창 안에 안쪽 창을 연다(설정 창 안 확인창 꼴). */
function Nested({ outerEsc }: { outerEsc: () => void }) {
  const [inner, setInner] = useState(true);
  return (
    <Win name="바깥" onEscape={outerEsc}>
      <button>바깥 단추</button>
      {inner && (
        <Win name="안쪽" onEscape={() => setInner(false)}>
          <input aria-label="안쪽 칸" />
          <button>안쪽 끝</button>
        </Win>
      )}
    </Win>
  );
}

const btn = (name: string) => screen.getByRole("button", { name });

describe("useFocusTrap", () => {
  it("대상: 쓸 수 있는 input·textarea·select·button 과 tabindex 0 이상, 비활성·음수 tabindex 는 건너뛴다", async () => {
    render(
      <Win name="창" onEscape={() => {}}>
        <button>첫</button>
        <button disabled>꺼짐</button>
        <textarea aria-label="본문" />
        <select aria-label="고르기">
          <option>하나</option>
        </select>
        <div tabIndex={-1}>음수</div>
        <div tabIndex={0} role="button" aria-label="끝" />
      </Win>,
    );
    act(() => screen.getByRole("textbox", { name: "본문" }).focus());
    await userEvent.tab();
    expect(screen.getByRole("combobox", { name: "고르기" })).toHaveFocus();
    await userEvent.tab();
    expect(btn("끝")).toHaveFocus();
    await userEvent.tab();
    expect(btn("첫")).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(btn("끝")).toHaveFocus();
  });

  it("Tab 이 닿지 않는 hidden(조상 포함)·tabindex -1 입력칸은 끝 대상이 아니다: 실제 마지막 단추에서 Tab → 첫 대상", async () => {
    render(
      <Win name="창" onEscape={() => {}}>
        <button>첫</button>
        <button>끝</button>
        <div hidden>
          <button>숨은 칸 안</button>
        </div>
        <input tabIndex={-1} aria-label="음수 칸" />
        <input type="file" hidden aria-label="파일" />
      </Win>,
    );
    act(() => btn("끝").focus());
    await userEvent.tab();
    expect(btn("첫")).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(btn("끝")).toHaveFocus();
  });

  it("라디오 묶음은 고른 하나만 대상이다", async () => {
    render(
      <Win name="창" onEscape={() => {}}>
        <input type="radio" name="r" aria-label="가" />
        <input type="radio" name="r" aria-label="나" defaultChecked />
        <button>가운데</button>
        <input type="radio" name="s" aria-label="다" defaultChecked />
        <input type="radio" name="s" aria-label="라" />
      </Win>,
    );
    act(() => screen.getByRole("radio", { name: "다" }).focus());
    await userEvent.tab();
    expect(screen.getByRole("radio", { name: "나" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("radio", { name: "다" })).toHaveFocus();
  });

  it("창이 겹치면 맨 안쪽만 가두고 Esc 도 맨 안쪽만 닫는다, 포커스가 창 밖이어도 같다", async () => {
    const outerEsc = vi.fn();
    const onDoc = vi.fn();
    document.addEventListener("keydown", onDoc);
    render(<Nested outerEsc={outerEsc} />);
    act(() => btn("안쪽 끝").focus());
    await userEvent.tab();
    expect(screen.getByRole("textbox", { name: "안쪽 칸" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(btn("안쪽 끝")).toHaveFocus();

    // 바깥 창에 남은 포커스·창 밖 포커스도 안쪽 창으로 보낸다.
    act(() => btn("바깥 단추").focus());
    await userEvent.tab();
    expect(screen.getByRole("textbox", { name: "안쪽 칸" })).toHaveFocus();
    act(() => (document.activeElement as HTMLElement).blur());
    await userEvent.tab();
    expect(screen.getByRole("textbox", { name: "안쪽 칸" })).toHaveFocus();

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "안쪽" })).not.toBeInTheDocument();
    expect(outerEsc).not.toHaveBeenCalled();
    expect(onDoc).not.toHaveBeenCalledWith(expect.objectContaining({ key: "Escape" }));
    document.removeEventListener("keydown", onDoc);

    act(() => btn("바깥 단추").focus());
    await userEvent.keyboard("{Escape}");
    expect(outerEsc).toHaveBeenCalledTimes(1);
  });
});
