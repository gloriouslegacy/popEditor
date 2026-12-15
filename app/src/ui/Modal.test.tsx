import { describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Modal } from "./Modal";
import styles from "./Modal.module.css";

function Opener({ onClose = () => {}, withInput = true }: { onClose?: () => void; withInput?: boolean }) {
  const [open, setOpen] = useState(false);
  const close = () => {
    onClose();
    setOpen(false);
  };
  return (
    <>
      <button onClick={() => setOpen(true)}>열기</button>
      {open && (
        <Modal title="이름 변경" onClose={close} testId="dlg">
          {withInput && <input aria-label="이름" defaultValue="첫 이름" />}
          <button>취소</button>
          <button>저장</button>
        </Modal>
      )}
    </>
  );
}

const openModal = async (props?: Parameters<typeof Opener>[0]) => {
  render(<Opener {...props} />);
  await userEvent.click(screen.getByRole("button", { name: "열기" }));
};

describe("Modal", () => {
  it("제목으로 이름 붙은 대화상자를 그린다", async () => {
    await openModal();
    const dlg = screen.getByRole("dialog", { name: "이름 변경" });
    expect(dlg).toHaveAttribute("aria-modal", "true");
    expect(dlg).toHaveAttribute("data-testid", "dlg");
  });

  it("첫 요소가 입력칸이면 포커스하고 글자를 모두 선택한다", async () => {
    await openModal();
    const input = screen.getByRole<HTMLInputElement>("textbox", { name: "이름" });
    expect(input).toHaveFocus();
    expect([input.selectionStart, input.selectionEnd]).toEqual([0, "첫 이름".length]);
  });

  it("입력칸이 없으면 첫 버튼으로 포커스한다", async () => {
    await openModal({ withInput: false });
    expect(screen.getByRole("button", { name: "취소" })).toHaveFocus();
  });

  it("Tab 과 Shift+Tab 이 대화상자 안에서 돈다", async () => {
    await openModal();
    const input = screen.getByRole("textbox", { name: "이름" });
    const save = screen.getByRole("button", { name: "저장" });
    await userEvent.tab();
    await userEvent.tab();
    expect(save).toHaveFocus();
    await userEvent.tab();
    expect(input).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(save).toHaveFocus();
  });

  it("wide 면 넓은 창 클래스를 더하고, 없으면 기본 폭만", () => {
    const { rerender } = render(
      <Modal title="넓은 창" onClose={() => {}} testId="dlg" wide>
        <button>닫기</button>
      </Modal>,
    );
    expect(styles.wide).toBeTruthy();
    expect(screen.getByTestId("dlg")).toHaveClass(styles.modal, styles.wide);
    rerender(
      <Modal title="넓은 창" onClose={() => {}} testId="dlg">
        <button>닫기</button>
      </Modal>,
    );
    expect(screen.getByTestId("dlg")).toHaveClass(styles.modal);
    expect(screen.getByTestId("dlg")).not.toHaveClass(styles.wide);
  });

  it("Esc 로 onClose 를 부르고 닫히면 연 버튼으로 포커스를 돌려준다", async () => {
    const onClose = vi.fn();
    await openModal({ onClose });
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "열기" })).toHaveFocus();
  });
});
