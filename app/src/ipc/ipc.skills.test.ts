import { describe, expect, it } from "vitest";
import { infoMock, invokeMock, logMock } from "./ipc.testkit";
import { limits } from "../domain";
import { AppError, jobs, skills, type ImportResult, type SkillInput, type SkillRow } from "./index";
import type { ExportResult } from "./skills";

const row: SkillRow = {
  name: "poster-layout",
  title: "Poster layout",
  titleKey: "L_SKILL_POSTER_TITLE",
  description: "",
  when: "auto",
  where: ["generate", "edit"],
  enabled: true,
  builtin: true,
  bodyBytes: 120,
};
const imported: ImportResult = { status: "saved", name: "my-skill", row, skipped: 2, fixed: false };

describe("skills 관리 명령", () => {
  it("list·get·remove·setEnabled 는 명령 이름과 인자를 그대로 넘긴다", async () => {
    invokeMock.mockResolvedValueOnce([row]).mockResolvedValueOnce(null).mockResolvedValueOnce(null).mockResolvedValueOnce(row);
    await expect(skills.list()).resolves.toEqual([row]);
    await expect(skills.get("nope")).resolves.toBeNull();
    await expect(skills.remove("my-skill")).resolves.toBeNull();
    await expect(skills.setEnabled("poster-layout", false)).resolves.toEqual(row);
    expect(invokeMock.mock.calls).toEqual([
      ["skills_list", undefined, undefined],
      ["skills_get", { name: "nope" }, undefined],
      ["skills_delete", { name: "my-skill" }, undefined],
      ["skills_set_enabled", { name: "poster-layout", enabled: false }, undefined],
    ]);
  });

  it("save 는 폼 값을 skill 하나로 넘기고 exists 를 그대로 돌려준다", async () => {
    const skill: SkillInput = {
      original: null,
      name: "my-skill",
      title: "My skill",
      description: "",
      body: "body",
      when: "manual",
      where: ["edit"],
      overwrite: false,
    };
    invokeMock.mockResolvedValueOnce({ status: "exists" });
    await expect(skills.save(skill)).resolves.toEqual({ status: "exists" });
    expect(invokeMock).toHaveBeenCalledExactlyOnceWith("skills_save", { skill }, undefined);
  });

  it("경계 거부(E_READONLY) 는 AppError 로 던지고 다시 로그하지 않는다", async () => {
    invokeMock.mockRejectedValueOnce({ code: "E_READONLY", message: "skills_delete E_READONLY", params: {} });
    await expect(skills.remove("poster-layout")).rejects.toBeInstanceOf(AppError);
    expect(logMock).not.toHaveBeenCalled();
  });
});

describe("skills 가져오기·내보내기", () => {
  it("importFolder·importZip 은 overwrite(기본 false)만 넘기고, 대화상자 취소는 null", async () => {
    invokeMock.mockResolvedValueOnce(imported).mockResolvedValueOnce(null);
    await expect(skills.importFolder()).resolves.toEqual(imported);
    await expect(skills.importZip(true)).resolves.toBeNull();
    expect(invokeMock.mock.calls).toEqual([
      ["skills_import_folder", { overwrite: false }, undefined],
      ["skills_import_zip", { overwrite: true }, undefined],
    ]);
  });

  it("importText 는 글을 raw UTF-8 본문과 x-overwrite 헤더로 보낸다", async () => {
    invokeMock.mockResolvedValue(imported);
    await skills.importText("---\nname: 한글\n---\n");
    await skills.importText("x", true);
    const [cmd, body, options] = invokeMock.mock.calls[0];
    expect(cmd).toBe("skills_import_text");
    expect(body).toEqual(new TextEncoder().encode("---\nname: 한글\n---\n"));
    expect(options).toEqual({ headers: { "x-overwrite": "0" } });
    expect(invokeMock.mock.calls[1][2]).toEqual({ headers: { "x-overwrite": "1" } });
  });

  it("붙여넣기 글이 UTF-8 바이트로 2MB 를 넘으면 백엔드를 부르지 않고 E_FILE_SIZE, INFO 한 줄", async () => {
    const max = limits.skillPasteMaxBytes;
    invokeMock.mockResolvedValue(imported);
    await skills.importText("a".repeat(max));
    expect(invokeMock).toHaveBeenCalledOnce();
    // 한글 한 글자 = 3바이트라 글자 수는 상한 아래여도 바이트로는 넘는다.
    const err = await skills.importText("가".repeat(max / 3 + 1)).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(AppError);
    expect(err).toMatchObject({ code: "E_FILE_SIZE", params: { file: "SKILL.md", limit: "2" } });
    expect(invokeMock).toHaveBeenCalledOnce();
    expect(infoMock.mock.calls).toEqual([["skills_import_text E_FILE_SIZE"]]);
  });

  it("importLink 는 link·overwrite, export 는 name·language 를 넘기고 저장 파일 이름·취소 null 을 돌려준다", async () => {
    const saved: ExportResult = { status: "saved", file: "my-skill.zip" };
    invokeMock.mockResolvedValueOnce(imported).mockResolvedValueOnce(saved).mockResolvedValueOnce(null);
    await skills.importLink("https://github.com/o/r/tree/main/s", false);
    await expect(skills.export("my-skill", "en")).resolves.toEqual(saved);
    await expect(skills.export("my-skill", "ko")).resolves.toBeNull();
    expect(invokeMock.mock.calls).toEqual([
      ["skills_import_link", { link: "https://github.com/o/r/tree/main/s", overwrite: false }, undefined],
      ["skills_export", { name: "my-skill", language: "en" }, undefined],
      ["skills_export", { name: "my-skill", language: "ko" }, undefined],
    ]);
  });
});

describe("jobs 요청의 skills", () => {
  it("generate 요청의 skills 칸을 고른 순서 그대로 넘긴다", async () => {
    const request: jobs.GenerateRequest = {
      presetId: "p1",
      prompt: "p",
      attachments: [],
      templateId: null,
      count: 1,
      provider: "auto",
      skills: ["b-skill", "a-skill"],
    };
    invokeMock.mockResolvedValueOnce("00ab");
    await jobs.generate(request, () => {});
    expect(invokeMock.mock.calls[0][1]).toMatchObject({ request: { skills: ["b-skill", "a-skill"] } });
  });
});
