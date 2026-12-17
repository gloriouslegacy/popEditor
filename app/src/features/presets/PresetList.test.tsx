import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { PresetList } from "./PresetList";

const EMPTY = "아직 프리셋이 없습니다.";
const HINT = "새 프리셋을 눌러 화면 크기와 출력 방식을 정하세요.";
const renderList = (items: [] | null) => render(<PresetList title="프리셋" items={items} selected={null} busy={false} onSelect={vi.fn()} />);

describe("PresetList 빈 목록 (T21.2)", () => {
  it("빈 목록이면 안내 두 줄을 보인다", () => {
    renderList([]);
    expect(screen.getByText(EMPTY)).toBeInTheDocument();
    expect(screen.getByText(HINT)).toBeInTheDocument();
  });

  it("아직 못 읽었으면 안내를 띄우지 않는다", () => {
    renderList(null);
    expect(screen.queryByText(EMPTY)).not.toBeInTheDocument();
    expect(screen.queryByText(HINT)).not.toBeInTheDocument();
  });
});
