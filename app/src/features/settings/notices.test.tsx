import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { app, AppError } from "../../ipc";
import { formatError } from "../../ui/messages";
import { AboutSection } from "./AboutSection";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  app: { version: vi.fn(), notices: vi.fn() },
}));

const TEXT = "lock-fingerprint npm=0 cargo=0\n\nreact 19.2.0 MIT\n\nPermission is hereby granted, free of charge...";

beforeEach(() => {
  vi.mocked(app.version).mockReset().mockResolvedValue("0.0.1");
  vi.mocked(app.notices).mockReset().mockResolvedValue(TEXT);
});

function show() {
  render(<AboutSection onUpdateFound={vi.fn()} />);
  const group = screen.getByRole("heading", { name: "오픈 소스" }).parentElement!;
  return within(group).getByRole("button", { name: "고지 보기" });
}

describe("오픈 소스 고지(F27)", () => {
  it("오픈 소스 묶음 첫 줄은 `오픈 소스 고지 · 고지 보기`, 그다음 소스 코드", () => {
    show();
    const group = screen.getByRole("heading", { name: "오픈 소스" }).parentElement!;
    const rows = within(group).getAllByRole("listitem");
    expect(rows.map((r) => r.textContent)).toEqual(["오픈 소스 고지고지 보기", "소스 코드GitHub에서 보기"]);
  });

  it("T27.1 누르면 넓은 창에 고지 전체 — 제목·고정폭 pre(Tab 으로 닿아 키보드 스크롤)·Esc 로 닫고 연 단추로 포커스", async () => {
    const user = userEvent.setup();
    const view = show();
    await user.click(view);

    const dialog = await screen.findByRole("dialog", { name: "오픈 소스 고지" });
    expect(app.notices).toHaveBeenCalledOnce();
    const body = dialog.querySelector("pre")!;
    expect(body.textContent).toBe(TEXT);
    expect(body).toHaveAttribute("tabindex", "0");
    expect(within(dialog).queryByRole("textbox")).toBeNull();
    expect(within(dialog).getByRole("button", { name: "닫기" })).toHaveFocus();
    await user.tab();
    expect(body).toHaveFocus();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(view).toHaveFocus();
  });

  it("T27.1 닫기 단추로도 닫히고 다시 열 수 있다", async () => {
    const user = userEvent.setup();
    const view = show();
    await user.click(view);
    await user.click(await screen.findByRole("button", { name: "닫기" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(view).toHaveFocus();
    await user.click(view);
    expect(await screen.findByRole("dialog", { name: "오픈 소스 고지" })).toBeInTheDocument();
  });

  it.each([
    new AppError("E_FILE_SIZE", "app_notices E_FILE_SIZE", { file: "THIRD-PARTY-NOTICES.txt", limit: "4" }),
    new AppError("E_FILE_BROKEN", "app_notices E_FILE_BROKEN", { file: "THIRD-PARTY-NOTICES.txt" }),
  ])("T27.5 읽기 오류 $code 면 그 줄 아래 오류, 창은 열지 않음 — 다시 눌러 성공하면 오류를 지우고 연다", async (err) => {
    vi.mocked(app.notices).mockRejectedValueOnce(err);
    const user = userEvent.setup();
    const view = show();
    await user.click(view);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(formatError(err));
    expect(view.closest("li")).toContainElement(alert);
    expect(screen.queryByRole("dialog")).toBeNull();

    await user.click(view);
    expect(await screen.findByRole("dialog", { name: "오픈 소스 고지" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
