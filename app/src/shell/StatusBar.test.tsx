import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { StatusBar } from "./StatusBar";

describe("StatusBar", () => {
  it("왼쪽 상태 문구·connBadge 자리·버전을 표시한다", () => {
    render(<StatusBar left={<span>저장됨 14:02</span>} version="v0.0.1" connBadge="AI: 확인 전" />);
    expect(screen.getByText("저장됨 14:02")).toBeInTheDocument();
    expect(screen.getByTestId("connBadge")).toHaveTextContent("AI: 확인 전");
    expect(screen.getByTestId("connBadge")).toHaveAttribute("id", "connBadge");
    expect(screen.getByText("v0.0.1")).toBeInTheDocument();
  });
});
