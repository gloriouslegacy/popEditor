import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Placeholder } from "./Placeholder";

describe("Placeholder", () => {
  it("제목과 준비 중을 표시한다", () => {
    render(<Placeholder title="프리셋" />);
    expect(screen.getByRole("heading", { name: "프리셋" })).toBeInTheDocument();
    expect(screen.getByText("준비 중")).toBeInTheDocument();
  });
});
