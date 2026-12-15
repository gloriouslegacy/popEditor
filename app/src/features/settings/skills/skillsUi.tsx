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
  when: "L_FIELD_SKILL_WHEN",
  where: "L_FIELD_SKILL_WHERE",
  skills: "L_FIELD_SKILLS",
  entries: "L_FIELD_SKILL_ENTRIES",
};

/** 오류 글. 백엔드는 field 에 칸 이름을 실으므로 라벨 키로 바꿔 화면 언어로 보인다. */
export const errorText = (e: AppError): string => {
  const label = LABEL[e.params.field ?? ""];
  return formatError({ code: e.code, params: label ? { ...e.params, field: label } : e.params });
};

/** 안내(status)·오류(alert) 상자, 한 줄에 한 문장: 오류는 빨간 막대와 경고 아이콘(안내는 info)으로 색 말고도 구분된다. */
export const NoteBox = ({ text, bad = false }: { text: string | string[]; bad?: boolean }) => (
  <div className={bad ? `${styles.note} ${styles.bad}` : styles.note} role={bad ? "alert" : "status"}>
    <Icon name={bad ? "warning" : "info"} />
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
);
