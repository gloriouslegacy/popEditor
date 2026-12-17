import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { AiPanel } from "./AiPanel";

function setup() {
  const view = render(
    <AiPanel title="AI 편집" icon="spark" foldLabel="접기" unfoldLabel="펼치기" footer={<textarea aria-label="입력" />}>
      <p>본문</p>
    </AiPanel>,
  );
  return { view, fold: () => screen.getByRole("button", { name: /접기|펼치기/ }) };
}

describe("AiPanel", () => {
  it("제목과 머리 아이콘을 표시한다", () => {
    const { view } = setup();
    expect(screen.getByRole("region", { name: "AI 편집" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "AI 편집" })).toBeVisible();
    expect(view.container.querySelectorAll(".vh")).toHaveLength(0);
    expect(view.container.querySelectorAll("svg")).toHaveLength(2);
  });

  it("접기 단추가 aria-expanded 를 바꾸고 본문·footer 를 숨겼다가 다시 보인다", () => {
    const { fold } = setup();
    const button = fold();
    const controlled = document.getElementById(button.getAttribute("aria-controls") ?? "");
    expect(controlled).toContainElement(screen.getByText("본문"));
    expect(controlled).toContainElement(screen.getByLabelText("입력"));
    expect(button).toHaveAttribute("aria-expanded", "true");
    expect(button).toHaveAccessibleName("접기");

    fireEvent.change(screen.getByLabelText("입력"), { target: { value: "남는 글" } });
    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(button).toHaveAccessibleName("펼치기");
    expect(screen.getByText("본문")).not.toBeVisible();
    expect(screen.getByLabelText("입력")).not.toBeVisible();
    expect(screen.getByRole("heading", { hidden: true })).toHaveClass("vh");

    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("본문")).toBeVisible();
    expect(screen.getByLabelText("입력")).toHaveValue("남는 글");
  });

  it("footer 는 스크롤 본문 밖의 별도 영역이고 본문 뒤에 온다", () => {
    setup();
    const body = screen.getByText("본문").parentElement!;
    const footerBox = screen.getByLabelText("입력").parentElement!;
    expect(body).not.toBe(footerBox);
    expect(body).not.toContainElement(footerBox);
    expect(footerBox).not.toContainElement(body);
    expect(body.parentElement).toBe(footerBox.parentElement);
    expect(body.compareDocumentPosition(footerBox) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
