import { useEffect, useRef, useState, type RefObject } from "react";
import { asAppError, skills, type AppError } from "../../../ipc";
import { getLanguage } from "../../../ui/messages";
import type { FormStart } from "./SkillForm";
import type { MenuItem } from "./SkillRow";
import { copyName } from "./skillRules";
import { getSkillsState, refresh, remove, setEnabled } from "./skillsStore";

/** 끝난 일 안내. 기본 스킬 제목은 화면 언어를 따르므로 글 대신 줄을 두고 그릴 때 만든다. */
export type Note = { code: string; row: skills.SkillRow; file?: string };

/** 안내·오류·기다림 상태와, 행 하나를 기다리는 요청(내보내기·폼에 넣을 본문 받기) 실행기. 기다리는 동안 행 조작을 막는다. */
function useOutcome() {
  const [note, setNote] = useState<Note | null>(null);
  const [failed, setFailed] = useState<AppError | null>(null);
  const [waiting, setWaiting] = useState(false);
  const begin = () => {
    setNote(null);
    setFailed(null);
  };
  const wait = async (cmd: string, req: () => Promise<void>) => {
    begin();
    setWaiting(true);
    try {
      await req();
    } catch (e) {
      setFailed(asAppError(e, cmd, "skills"));
    } finally {
      setWaiting(false);
    }
  };
  return { note, setNote, failed, waiting, begin, wait };
}

/** 열린 폼. 이름을 바꿔 저장하면 폼을 연 줄의 단추가 사라져 포커스가 창 밖으로 빠진다 — 그때는 찾기 칸으로. */
function useFormState(search: RefObject<HTMLInputElement | null>) {
  const [form, setForm] = useState<FormStart | null>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    if (wasOpen.current && !form && document.activeElement === document.body) search.current?.focus();
    wasOpen.current = form !== null;
  }, [form, search]);
  return [form, setForm] as const;
}

/** 스킬 절의 동작 묶음: 내보내기·삭제·켜기·폼 열기와 그 결과 안내·오류(`begin` = 지난 안내·오류 지우기). `search` 는 포커스를 잃을 때 돌아갈 찾기 칸. */
export function useSkillActions(search: RefObject<HTMLInputElement | null>) {
  const { note, setNote, failed, waiting, begin, wait } = useOutcome();
  const [form, setForm] = useFormState(search);
  const [asking, setAsking] = useState<skills.SkillRow | null>(null);
  const exportRow = (row: skills.SkillRow) =>
    wait("skills_export", async () => {
      const done = await skills.export(row.name, getLanguage());
      if (done) setNote({ code: "I_SKILL_EXPORTED", row, file: done.file });
    });
  /** 편집·복제는 본문을 받아 연다. 그사이 앱 밖에서 지워졌으면(null) 목록만 다시 읽는다. */
  const openForm = (mode: "edit" | "copy", row: skills.SkillRow) =>
    wait("skills_get", async () => {
      const doc = await skills.get(row.name);
      if (!doc) return void (await refresh());
      const names = (getSkillsState().rows ?? []).map((r) => r.name);
      setForm({ mode, doc, name: mode === "edit" ? doc.name : copyName(doc.name, names) });
    });
  const removeRow = async (row: skills.SkillRow) => {
    setAsking(null);
    begin();
    if (!(await remove(row.name))) return;
    setNote({ code: "I_SKILL_DELETED", row });
    // 지운 줄의 더 보기 단추가 사라져 포커스가 창 밖으로 빠지므로 찾기 칸으로 보낸다.
    search.current?.focus();
  };
  const toggle = (row: skills.SkillRow) => {
    begin();
    void setEnabled(row.name, !row.enabled);
  };
  // 기본 스킬은 고칠 수 없어 복제로 내 스킬을 만든다(F15).
  const menu = (row: skills.SkillRow): MenuItem[] => [
    ...(row.builtin ? [] : [["L_SKILL_EDIT", () => void openForm("edit", row)] as MenuItem]),
    ["L_SKILL_DUPLICATE", () => void openForm("copy", row)],
    ["L_SKILL_EXPORT", () => void exportRow(row)],
    ...(row.builtin ? [] : [["L_REMOVE", () => setAsking(row), true] as MenuItem]),
  ];
  const openNew = () => {
    begin();
    setForm({ mode: "new" });
  };
  const saved = (row?: skills.SkillRow) => {
    setForm(null);
    if (row) setNote({ code: "I_SKILL_SAVED", row });
  };
  const closeForm = () => setForm(null);
  const closeAsk = () => setAsking(null);
  return { note, failed, waiting, asking, form, menu, toggle, removeRow, openNew, saved, closeForm, closeAsk, begin };
}
