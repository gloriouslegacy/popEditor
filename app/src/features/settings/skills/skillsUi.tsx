import type { KeyboardEvent } from "react";
import type { AppError } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { Modal } from "../../../ui/Modal";
import { format, formatError } from "../../../ui/messages";
import styles from "./Skills.module.css";

/** 백엔드·사전 검사 params.field → 라벨 키. `skills`(내 스킬 개수)·`entries`(가져올 폴더·zip 항목 수)는 칸이 아니라 상자에 보인다. */
export const LABEL: Record<string, string> = {
  name: "L_FIELD_NAME",
  title: "L_FIELD_SKILL_TITLE",
  description: "L_FIELD_SKILL_DESC",
  body: "L_FIELD_SKILL_BODY",
  where: "L_FIELD_SKILL_WHERE",
  skills: "L_FIELD_SKILLS",
  entries: "L_FIELD_SKILL_ENTRIES",
};

/** 오류 글. 백엔드는 field 에 칸 이름을 실으므로 라벨 키로 바꿔 화면 언어로 보인다. */
export const errorText = (e: AppError): string => {
  const label = LABEL[e.params.field ?? ""];
  return formatError({ code: e.code, params: label ? { ...e.params, field: label } : e.params });
};

/**
 * Esc·Tab 은 이 창 안에서 끝낸다. 설정 창·Modal 은 document 에서 받아 각자 가두는데, 둘 다 textarea 를 모르고
 * 설정 창이 먼저 받아 창 밖으로 보내므로 React 루트에서 멈추고 여기서 가둔다.
 */
export const modalKeys = (close: () => void) => (e: KeyboardEvent<HTMLDivElement>) => {
  if (e.key !== "Escape" && e.key !== "Tab") return;
  e.stopPropagation();
  if (e.key === "Escape") return close();
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>("input:enabled, textarea:enabled, button:enabled")];
  const at = items.indexOf(document.activeElement as HTMLElement);
  if (at !== -1 && at !== (e.shiftKey ? 0 : items.length - 1)) return;
  e.preventDefault();
  items[e.shiftKey ? items.length - 1 : 0]?.focus();
};

/** 안내(status)·오류(alert) 상자, 한 줄에 한 문장: 오류는 빨간 막대와 경고 아이콘으로 색 말고도 구분된다. */
export const NoteBox = ({ text, bad = false }: { text: string | string[]; bad?: boolean }) => (
  <div className={bad ? `${styles.note} ${styles.bad}` : styles.note} role={bad ? "alert" : "status"}>
    {bad && <Icon name="warning" />}
    <div>
      {[text].flat().map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  </div>
);

type SameNameProps = { name: string; onYes: () => void; onNo: () => void };

/** 같은 이름의 내 스킬이 있을 때(`exists`) 덮어쓸지 묻는다(F15). Esc·취소는 이 확인창만 닫고 뒤 창은 그대로. */
export const SameName = ({ name, onYes, onNo }: SameNameProps) => (
  <div onKeyDown={modalKeys(onNo)}>
    <Modal title={format("L_SKILL_SAME_NAME_TITLE")} onClose={onNo} testId="skillSameName">
      <p>{format("I_SKILL_SAME_NAME", { name })}</p>
      <div className={styles.actions}>
        <button type="button" className={styles.btn} onClick={onNo}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={`${styles.btn} ${styles.pri}`} onClick={onYes}>
          {format("L_SKILL_OVERWRITE")}
        </button>
      </div>
    </Modal>
  </div>
);
