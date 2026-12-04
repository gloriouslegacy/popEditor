import { describe, expect, it } from "vitest";

describe("테스트 환경", () => {
  it("jsdom 과 jest-dom 매처가 동작한다", () => {
    const el = document.createElement("p");
    el.textContent = "준비 완료";
    document.body.append(el);
    expect(el).toBeInTheDocument();
    expect(el).toHaveTextContent("준비 완료");
  });
});
