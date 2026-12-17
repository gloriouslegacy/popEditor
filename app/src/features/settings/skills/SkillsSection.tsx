import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { skills } from "../../../ipc";
import { formatCount } from "../../../ui/format";
import { Icon } from "../../../ui/Icon";
import { Modal } from "../../../ui/Modal";
import { format } from "../../../ui/messages";
import { importLines, useImportFlow } from "./importFlow";
import { ImportMenu } from "./ImportMenu";
import { SkillForm } from "./SkillForm";
import list from "./SkillList.module.css";
import { filterSkills, shownTitle } from "./skillRules";
import { SkillRow } from "./SkillRow";
import styles from "./Skills.module.css";
import { clearError, refresh, useSkills } from "./skillsStore";
import { errorText, NoteBox } from "./skillsUi";
import { useSkillActions } from "./useSkillActions";

/** 절 맨 위 소개, 한 줄에 한 문장. */
const INTRO = ["L_SKILL_INTRO", "L_SKILL_INTRO_CALL", "L_SKILL_INTRO_AUTO"];

/** 목록 묶음: 제목 키·기본 스킬인지. */
const GROUPS = [
  ["L_SKILL_GROUP_BUILTIN", true],
  ["L_SKILL_GROUP_MINE", false],
] as const;

/** 설정 창 `스킬` 절(F15·F21): 소개·가져오기·새 스킬·찾기·묶음 목록(기본 스킬 → 내 스킬)·켜기·편집·복제·내보내기·삭제 확인. */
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
  const clearQuery = () => {
    setQuery("");
    search.current?.focus();
  };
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
          <button type="button" className={`${styles.btn} ${styles.pri}`} onClick={openNew}>
            <Icon name="plus" />
            {format("L_SKILL_NEW")}
          </button>
        </div>
      </div>
      {note && <NoteBox text={format(note.code, { title: shownTitle(note.row), file: note.file ?? "" })} />}
      {shownError && <NoteBox bad text={errorText(shownError)} />}
      {imp.note && <NoteBox text={importLines(imp.note)} />}
      {imp.failed && <NoteBox bad text={errorText(imp.failed)} />}
      <div className={styles.find}>
        <label htmlFor={searchId}>{format("L_SKILL_SEARCH")}</label>
        <input ref={search} id={searchId} type="search" autoComplete="off" placeholder={format("L_SKILL_SEARCH_HINT")} value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {rows === null && !error && <p role="status">{format("I_SKILL_LOADING")}</p>}
      {GROUPS.map(([title, builtin]) => (
        <SkillGroup key={title} title={title}>
          {shown
            .filter((row) => row.builtin === builtin)
            .map((row) => (
              <SkillRow key={row.name} row={row} busy={busy || waiting || imp.busy} items={menu(row)} onToggle={() => toggle(row)} />
            ))}
        </SkillGroup>
      ))}
      {rows && !rows.length && <p className={styles.none}>{format("I_SKILL_LIST_EMPTY")}</p>}
      {rows && rows.length > 0 && !shown.length && (
        <div className={list.empty}>
          <p>{format("I_SKILL_SEARCH_EMPTY")}</p>
          <button type="button" className={styles.btn} onClick={clearQuery}>
            {format("L_SKILL_SEARCH_CLEAR")}
          </button>
        </div>
      )}
      {asking && <DeleteConfirm row={asking} onYes={() => void removeRow(asking)} onClose={closeAsk} />}
      {form && <SkillForm start={form} onSaved={saved} onClose={closeForm} />}
    </div>
  );
}

/** 목록 묶음 하나: 제목 + 개수, 찾기에 걸린 줄이 없으면 묶음째 감춘다. 목록 이름은 묶음 제목. */
function SkillGroup({ title, children }: { title: string; children: ReactNode[] }) {
  const id = useId();
  if (!children.length) return null;
  return (
    <section className={list.group} aria-labelledby={id}>
      <div className={list.ghead}>
        <h4 id={id}>{format(title)}</h4>
        <small>{format("L_SKILL_GROUP_COUNT", { n: formatCount(children.length) })}</small>
      </div>
      <ul className={list.box} aria-labelledby={id}>
        {children}
      </ul>
    </section>
  );
}

type ConfirmProps ={ row: skills.SkillRow; onYes: () => void; onClose: () => void };

/** 내 스킬 삭제는 되돌릴 수 없어 한 번 확인한다(기본 스킬은 메뉴에 삭제가 없음). */
function DeleteConfirm({ row, onYes, onClose }: ConfirmProps) {
  return (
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
  );
}
