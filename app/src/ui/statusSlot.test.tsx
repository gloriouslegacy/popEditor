import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { StatusSlot, StatusSlots, useStatusTarget } from "./statusSlot";

function Bar() {
  return (
    <footer>
      <span data-testid="left" ref={useStatusTarget("left")} />
      <span data-testid="right" ref={useStatusTarget("right")} />
    </footer>
  );
}

function App({ showScreen, showBar = true }: { showScreen: boolean; showBar?: boolean }) {
  return (
    <StatusSlots>
      {showScreen && (
        <main>
          <StatusSlot side="left">요소 3개</StatusSlot>
          <StatusSlot side="right">51%</StatusSlot>
        </main>
      )}
      {showBar && <Bar />}
    </StatusSlots>
  );
}

describe("statusSlot", () => {
  it("화면이 넣은 내용이 상태줄 왼쪽·오른쪽 자리에 보인다", () => {
    render(<App showScreen />);
    expect(screen.getByTestId("left")).toHaveTextContent("요소 3개");
    expect(screen.getByTestId("right")).toHaveTextContent("51%");
    expect(screen.getByRole("main")).toBeEmptyDOMElement();
  });

  it("화면이 언마운트되면 자리가 빈다", () => {
    const { rerender } = render(<App showScreen />);
    rerender(<App showScreen={false} />);
    expect(screen.getByTestId("left")).toBeEmptyDOMElement();
    expect(screen.getByTestId("right")).toBeEmptyDOMElement();
  });

  it("자리(host)가 없으면 아무것도 그리지 않는다", () => {
    const { unmount } = render(<App showScreen showBar={false} />);
    expect(screen.getByRole("main")).toBeEmptyDOMElement();
    expect(document.body).not.toHaveTextContent("요소 3개");
    unmount();
    render(<StatusSlot side="left">요소 3개</StatusSlot>);
    expect(document.body).not.toHaveTextContent("요소 3개");
  });
});
