import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { skills } from "../../../ipc";
import { Modal } from "../../../ui/Modal";
import { format, formatError } from "../../../ui/messages";
import { importLines, useImportFlow } from "./importFlow";
import { ImportMenu } from "./ImportMenu";
import { SkillForm } from "./SkillForm";
import { filterSkills, shownTitle } from "./skillRules";
import { SkillRow } from "./SkillRow";
import styles from "./Skills.module.css";
import { clearError, refresh, useSkills } from "./skillsStore";
import { errorText, NoteBox } from "./skillsUi";
import { useSkillActions } from "./useSkillActions";

/** 절 맨 위 소개, 한 줄에 한 문장. */
const INTRO = ["L_SKILL_INTRO", "L_SKILL_INTRO_CALL", "L_SKILL_INTRO_AUTO"];

/** 설정 창 `스킬` 절(F15): 소개·새로 만들기·찾기·목록(기본 4종 → 내 스킬)·켜기·편집·복제·내보내기·삭제 확인. */
export function SkillsSection() {
  const { rows, busy, error } = useSkills();
  const [query, setQuery] = useState("");
  const searchId = useId();
  const search = useRef<HTMLInputElement>(null);
  const { note, failed, waiting, asking, form, menu, toggle, removeRow, openNew, saved, closeForm, closeAsk, begin } =
    useSkillActions(search);
  const imp = useImportFlow(() => {
    begin();
    clearError();
  });
  const { clear: clearImport } = imp;

  // 절을 열 때마다 지난 오류를 지우고 목록을 다시 읽는다(앱 밖에서 바뀐 스킬 폴더·지난 읽기 실패).
  useEffect(() => {
    clearError();
    void refresh();
  }, []);

  const shown = filterSkills(rows ?? [], query);
  const shownError = failed ?? error;
  // 안내 상자는 마지막 일의 것 하나: 가져오기를 시작하면 지난 안내·오류를 지우고(onBegin), 뒤에 다른 동작이 안내·오류·창을 내면 가져오기 안내를 지운다.
  useEffect(() => {
    if (note || shownError || form || asking) clearImport();
  }, [note, shownError, form, asking, clearImport]);
  return (
    <div className={styles.section} data-testid="skillsSection">
      <div className={styles.head}>
        <div>
          {INTRO.map((k) => (
            <p key={k}>{format(k)}</p>
          ))}
        </div>
        <div className={styles.actions}>
          <ImportMenu flow={imp} />
          <button type="button" className={styles.btn} onClick={openNew}>
            {format("L_SKILL_NEW")}
          </button>
        </div>
      </div>
      {note && <NoteBox text={format(note.code, { title: shownTitle(note.row), file: note.file ?? "" })} />}
      {shownError && <NoteBox bad text={formatError(shownError)} />}
      {imp.note && <NoteBox text={importLines(imp.note)} />}
      {imp.failed && <NoteBox bad text={errorText(imp.failed)} />}
      <div className={styles.find}>
        <label htmlFor={searchId}>{format("L_SKILL_SEARCH")}</label>
        <input ref={search} id={searchId} type="search" autoComplete="off" placeholder={format("L_SKILL_SEARCH_HINT")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {rows === null && !error && <p role="status">{format("I_SKILL_LOADING")}</p>}
      {shown.length > 0 && (
        <ul className={styles.box} aria-label={format("L_SKILL_LIST")}>
          {shown.map((row) => (
            <SkillRow key={row.name} row={row} busy={busy || waiting || imp.busy} items={menu(row)} onToggle={() => toggle(row)} />
          ))}
        </ul>
      )}
      {rows && !shown.length && <p className={styles.none}>{format(rows.length ? "I_SKILL_SEARCH_EMPTY" : "I_SKILL_LIST_EMPTY")}</p>}
      {asking && <DeleteConfirm row={asking} onYes={() => void removeRow(asking)} onClose={closeAsk} />}
      {form && <SkillForm start={form} onSaved={saved} onClose={closeForm} />}
    </div>
  );
}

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
