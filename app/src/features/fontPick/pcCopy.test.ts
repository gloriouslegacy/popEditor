import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppError, fonts, log } from "../../ipc";
import { ensureCopied } from "./index";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  fonts: { copyPc: vi.fn() },
}));

const copyPc = vi.mocked(fonts.copyPc);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("ensureCopied (F20 복사 시점)", () => {
  it("pcId 가 없으면 복사하지 않고 그대로 돌려준다", async () => {
    const pick = { family: "BrandSans", weight: 300 };
    await expect(ensureCopied(pick)).resolves.toBe(pick);
    expect(copyPc).not.toHaveBeenCalled();
  });

  it("pcId 가 있으면 copyPc 한 번, 백엔드가 준 패밀리·굵기를 돌려준다", async () => {
    copyPc.mockResolvedValue({ family: "Malgun Gothic", weight: 700 });
    await expect(ensureCopied({ family: "Malgun Gothic", weight: 400, pcId: "a1" })).resolves.toEqual({ family: "Malgun Gothic", weight: 700 });
    expect(copyPc).toHaveBeenCalledExactlyOnceWith("a1");
  });

  it("백엔드 AppError 는 그대로 던지고 다시 남기지 않는다", async () => {
    const error = vi.spyOn(log, "error").mockImplementation(() => {});
    const fail = new AppError("E_FILE_BROKEN", "fonts_copy_pc E_FILE_BROKEN", { file: "a1" });
    copyPc.mockRejectedValue(fail);
    await expect(ensureCopied({ family: "Arial", weight: 400, pcId: "a1" })).rejects.toBe(fail);
    expect(error).not.toHaveBeenCalled();
    error.mockRestore();
  });

  it("AppError 가 아닌 실패는 E_IPC 로 바꿔 던지고 ERROR 한 줄", async () => {
    const error = vi.spyOn(log, "error").mockImplementation(() => {});
    copyPc.mockRejectedValue(new Error("boom"));
    await expect(ensureCopied({ family: "Arial", weight: 400, pcId: "a1" })).rejects.toMatchObject({ code: "E_IPC" });
    expect(error).toHaveBeenCalledExactlyOnceWith("fontPick fonts_copy_pc E_IPC");
    error.mockRestore();
  });
});
