import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppError, update } from "../ipc";
import { setLanguage } from "../ui/messages";
import { UpdateBar } from "./UpdateBar";

vi.mock("../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../ipc")>()),
  update: { check: vi.fn(), install: vi.fn() },
}));

const installMock = vi.mocked(update.install);

beforeEach(() => {
  installMock.mockReset();
});

describe("UpdateBar", () => {
  it("새 버전 문구와 지금 재시작·나중에 버튼을 표시한다", () => {
    render(<UpdateBar version="0.2.0" />);
    expect(screen.getByText("새 버전 0.2.0 —")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "나중에" })).toBeEnabled();
  });

  it("나중에 → 알림줄을 숨긴다", async () => {
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "나중에" }));
    expect(screen.queryByText("새 버전 0.2.0 —")).not.toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("지금 재시작 → install 호출, 진행 중 버튼 비활성", async () => {
    installMock.mockReturnValueOnce(new Promise(() => {}));
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(installMock).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "나중에" })).toBeDisabled();
  });

  it.each([
    ["E_UPDATE_VERIFY", "E_UPDATE_VERIFY: 업데이트 파일을 확인할 수 없어 설치하지 않았습니다"],
    ["E_UPDATE_DOWNLOAD", "E_UPDATE_DOWNLOAD: 업데이트를 내려받지 못했습니다"],
  ])("install 실패 %s → 알림줄 문구를 오류 메시지로 바꾸고 버튼을 다시 켠다", async (code, text) => {
    installMock.mockRejectedValueOnce(new AppError(code, `update_install ${code}`));
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(screen.queryByText("새 버전 0.2.0 —")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeEnabled();
  });

  it("install 이 AppError 가 아닌 오류로 실패해도 E_IPC 문구를 보이고 버튼을 다시 켠다", async () => {
    installMock.mockRejectedValueOnce(new TypeError("boom"));
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(await screen.findByText("E_IPC: 내부 오류가 발생했습니다 (update_install)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "나중에" })).toBeEnabled();
  });

  it("실패 후 재시도를 시작하면 이전 오류 문구를 지운다", async () => {
    installMock.mockRejectedValueOnce(new AppError("E_UPDATE_DOWNLOAD", "update_install E_UPDATE_DOWNLOAD"));
    installMock.mockReturnValueOnce(new Promise(() => {}));
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(await screen.findByText("E_UPDATE_DOWNLOAD: 업데이트를 내려받지 못했습니다")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(screen.queryByText("E_UPDATE_DOWNLOAD: 업데이트를 내려받지 못했습니다")).not.toBeInTheDocument();
    expect(screen.getByText("새 버전 0.2.0 —")).toBeInTheDocument();
  });

  it("오류가 보인 뒤 화면 언어를 en 으로 바꾸면 오류 문구도 en 으로 다시 그린다(F14 T14.3)", async () => {
    installMock.mockRejectedValueOnce(new AppError("E_UPDATE_VERIFY", "update_install E_UPDATE_VERIFY"));
    const { rerender } = render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(await screen.findByText("E_UPDATE_VERIFY: 업데이트 파일을 확인할 수 없어 설치하지 않았습니다")).toBeInTheDocument();
    act(() => setLanguage("en"));
    rerender(<UpdateBar version="0.2.0" />);
    expect(screen.getByText("E_UPDATE_VERIFY: Couldn't verify the update, so it wasn't installed.")).toBeInTheDocument();
  });

  it("install 이 성공(resolve)하면 앱 재시작까지 두 버튼을 비활성으로 둔다", async () => {
    installMock.mockResolvedValueOnce(undefined);
    render(<UpdateBar version="0.2.0" />);
    await userEvent.click(screen.getByRole("button", { name: "지금 재시작" }));
    expect(installMock).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "지금 재시작" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "나중에" })).toBeDisabled();
  });
});
