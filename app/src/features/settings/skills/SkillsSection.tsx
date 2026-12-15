import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { asAppError, skills, type AppError } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { Modal } from "../../../ui/Modal";
import { format, formatError, getLanguage } from "../../../ui/messages";
import { filterSkills, shownTitle } from "./skillRules";
import { SkillRow, type MenuItem } from "./SkillRow";
import styles from "./Skills.module.css";
import { clearError, refresh, remove, setEnabled, useSkills } from "./skillsStore";

/** 절 맨 위 소개, 한 줄에 한 문장. */
const INTRO = ["L_SKILL_INTRO", "L_SKILL_INTRO_CALL", "L_SKILL_INTRO_AUTO"];

/** 끝난 일 안내. 기본 스킬 제목은 화면 언어를 따르므로 글 대신 줄을 두고 그릴 때 만든다. */
type Note = { code: string; row: skills.SkillRow; file?: string };

/** 설정 창 `스킬` 절(F15): 소개·찾기·목록(기본 4종 → 내 스킬)·켜기·내보내기·삭제 확인. */
export function SkillsSection() {
  const { rows, busy, error } = useSkills();
  const [query, setQuery] = useState("");
  const [note, setNote] = useState<Note | null>(null);
  const [failed, setFailed] = useState<AppError | null>(null);
  const [exporting, setExporting] = useState(false);
  const [asking, setAsking] = useState<skills.SkillRow | null>(null);
  const searchId = useId();
  const search = useRef<HTMLInputElement>(null);

  // 절을 열 때마다 지난 오류를 지우고 목록을 다시 읽는다(앱 밖에서 바뀐 스킬 폴더·지난 읽기 실패).
  useEffect(() => {
    clearError();
    void refresh();
  }, []);

  const begin = () => {
    setNote(null);
    setFailed(null);
  };
  const exportRow = async (row: skills.SkillRow) => {
    begin();
    setExporting(true);
    try {
      const done = await skills.export(row.name, getLanguage());
      if (done) setNote({ code: "I_SKILL_EXPORTED", row, file: done.file });
    } catch (e) {
      setFailed(asAppError(e, "skills_export", "skills"));
    } finally {
      setExporting(false);
    }
  };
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
  const menu = (row: skills.SkillRow): MenuItem[] => [
    ["L_SKILL_EXPORT", () => void exportRow(row)],
    ...(row.builtin ? [] : [["L_REMOVE", () => setAsking(row), true] as MenuItem]),
  ];

  const shown = filterSkills(rows ?? [], query);
  const shownError = failed ?? error;
  return (
    <div className={styles.section} data-testid="skillsSection">
      <div>
        {INTRO.map((k) => (
          <p key={k}>{format(k)}</p>
        ))}
      </div>
      {note && <NoteBox text={format(note.code, { title: shownTitle(note.row), file: note.file ?? "" })} />}
      {shownError && <NoteBox bad text={formatError(shownError)} />}
      <div className={styles.find}>
        <label htmlFor={searchId}>{format("L_SKILL_SEARCH")}</label>
        <input ref={search} id={searchId} type="search" autoComplete="off" placeholder={format("L_SKILL_SEARCH_HINT")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {rows === null && !error && <p role="status">{format("I_SKILL_LOADING")}</p>}
      {shown.length > 0 && (
        <ul className={styles.box} aria-label={format("L_SKILL_LIST")}>
          {shown.map((row) => (
            <SkillRow key={row.name} row={row} busy={busy || exporting} items={menu(row)} onToggle={() => toggle(row)} />
          ))}
        </ul>
      )}
      {rows && !shown.length && <p className={styles.none}>{format(rows.length ? "I_SKILL_SEARCH_EMPTY" : "I_SKILL_LIST_EMPTY")}</p>}
      {asking && <DeleteConfirm row={asking} onYes={() => void removeRow(asking)} onClose={() => setAsking(null)} />}
    </div>
  );
}

/** 안내(status)·오류(alert) 상자: 오류는 빨간 막대와 경고 아이콘으로 색 말고도 구분된다. */
const NoteBox = ({ text, bad = false }: { text: string; bad?: boolean }) => (
  <div className={bad ? `${styles.note} ${styles.bad}` : styles.note} role={bad ? "alert" : "status"}>
    {bad && <Icon name="warning" />}
    <p>{text}</p>
  </div>
);

type ConfirmProps ={ row: skills.SkillRow; onYes: () => void; onClose: () => void };

/** 내 스킬 삭제는 되돌릴 수 없어 한 번 확인한다(기본 스킬은 메뉴에 삭제가 없음). */
function DeleteConfirm({ row, onYes, onClose }: ConfirmProps) {
  // 설정 창도 document 에서 Esc 를 받아 닫힌다. React 는 루트에서 먼저 받으므로 여기서 멈춰 확인창만 닫는다.
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    onClose();
  };
  return (
    <div onKeyDown={onKey}>
      <Modal title={format("L_SKILL_DELETE_TITLE")} onClose={onClose} testId="skillDelete">
        <p>{format("I_SKILL_DELETE_CONFIRM", { title: shownTitle(row) })}</p>
        <div className={styles.actions}>
          <button type="button" className={styles.btn} onClick={onClose}>
            {format("L_CANCEL")}
          </button>
          <button type="button" className={`${styles.btn} ${styles.danger}`} onClick={onYes}>
            {format("L_REMOVE")}
          </button>
        </div>
      </Modal>
    </div>
  );
}
