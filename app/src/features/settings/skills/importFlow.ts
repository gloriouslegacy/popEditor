import { useCallback, useRef, useState } from "react";
import { asAppError, skills, type AppError } from "../../../ipc";
import { format } from "../../../ui/messages";
import { shownTitle } from "./skillRules";
import { refresh } from "./skillsStore";

export type ImportWindow = "paste" | "link";

/** 가져온 뒤 안내. `skipped`·`fixed` 는 첫 응답 값이다(같은 이름 확인 뒤 다시 보낸 응답은 늘 0·false). */
export type ImportNote = { name: string; row?: skills.SkillRow; skipped: number; fixed: boolean };

/** 같은 이름 확인을 기다리는 첫 응답: `text` = 백엔드가 고쳐 받기를 마친 SKILL.md 전문. */
type Asked = ImportNote & { text: string };

type Request = () => Promise<skills.ImportResult | null>;

/** 안내 상자 줄: 가져옴 → 건너뛴 파일 수(있을 때) → 고쳐 받음(있을 때). */
export const importLines = (n: ImportNote): string[] => [
  format("I_SKILL_IMPORTED", { title: n.row ? shownTitle(n.row) : n.name }),
  ...(n.skipped > 0 ? [format("I_SKILL_SKIPPED_FILES", { n: n.skipped })] : []),
  ...(n.fixed ? [format("I_SKILL_FIXED")] : []),
];

/** 결과 상태: 창 안 오류(`error`)·안내 상자 오류(`failed`)·안내(`note`)·같은 이름 확인 대기(`asked`). */
function useOutcome() {
  const [error, setError] = useState<AppError | null>(null);
  const [failed, setFailed] = useState<AppError | null>(null);
  const [note, setNote] = useState<ImportNote | null>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  const clear = useCallback(() => {
    setNote(null);
    setFailed(null);
  }, []);
  const reset = () => {
    setAsked(null);
    setError(null);
    clear();
  };
  /** exists → 확인 대기, saved → 안내(skipped·fixed 는 첫 응답 값). saved 면 true, 취소(null)는 아무것도 안 함. */
  const settle = (r: skills.ImportResult | null, first?: Asked): boolean => {
    if (r?.status === "exists") setAsked({ name: r.name, row: r.row, skipped: r.skipped, fixed: r.fixed, text: r.text ?? "" });
    else if (r) setNote({ name: r.name, row: r.row, skipped: (first ?? r).skipped, fixed: (first ?? r).fixed });
    return r?.status === "saved";
  };
  const fail = (err: AppError, inWindow: boolean) => (inWindow ? setError(err) : setFailed(err));
  return { error, failed, note, asked, clear, reset, settle, fail, cancelAsk: () => setAsked(null) };
}

/**
 * 스킬 가져오기 네 경로(F15): 폴더·zip 은 백엔드가 OS 대화상자를 열고(취소 null = 아무것도 안 함), 붙여넣기·링크는 창에서.
 * `exists` 면 같은 이름 확인 뒤 받은 글을 `importText(text, true)` 로 다시 보낸다. 진행 중에는 다른 가져오기를 받지 않는다.
 * 오류는 창이 열려 있으면 창 안(`error`), 아니면 안내 상자(`failed`). `onBegin` = 창을 열거나 가져오기를 시작할 때 절의 지난 안내를 지움.
 */
export function useImportFlow(onBegin: () => void) {
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<ImportWindow | null>(null);
  const { reset, settle, fail, ...outcome } = useOutcome();
  const { asked } = outcome;
  // 같은 렌더 안의 연타는 busy state 를 아직 못 보므로 ref 로 막는다.
  const running = useRef(false);

  const run = async (cmd: string, req: Request, first?: Asked) => {
    if (running.current) return;
    running.current = true;
    onBegin();
    reset();
    setBusy(true);
    try {
      if (!settle(await req(), first)) return;
      setOpen(null);
      await refresh();
    } catch (e) {
      fail(asAppError(e, cmd, "skills"), open !== null);
    } finally {
      running.current = false;
      setBusy(false);
    }
  };

  return {
    ...outcome,
    busy,
    open,
    folder: () => run("skills_import_folder", () => skills.importFolder()),
    zip: () => run("skills_import_zip", () => skills.importZip()),
    paste: (text: string) => run("skills_import_text", () => skills.importText(text)),
    link: (link: string) => run("skills_import_link", () => skills.importLink(link.trim())),
    overwrite: () => asked && run("skills_import_text", () => skills.importText(asked.text, true), asked),
    openWindow: (kind: ImportWindow) => {
      if (running.current) return;
      onBegin();
      reset();
      setOpen(kind);
    },
    closeWindow: () => !running.current && setOpen(null),
  };
}

export type ImportFlow = ReturnType<typeof useImportFlow>;
