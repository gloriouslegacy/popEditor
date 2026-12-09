import { useId } from "react";
import type { ListItem } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import styles from "./Projects.module.css";

type Props = {
  item: ListItem;
  onOpen: (id: string) => void;
  onRename: (item: ListItem) => void;
  onDelete: (item: ListItem) => void;
};

/** RFC3339(저장한 컴퓨터의 로컬 오프셋)의 날짜·분까지를 그대로 `YYYY-MM-DD HH:MM` 으로. */
const when = (rfc3339: string) => rfc3339.slice(0, 16).replace("T", " ");

/** 프로젝트 카드(#projList 한 칸). 손상(meta 없음)은 "열 수 없음"·열기 비활성·삭제만. */
export function ProjectCard({ item, onOpen, onRename, onDelete }: Props) {
  const { meta } = item;
  const titleId = useId();
  const name = meta ? meta.name : format("L_PROJECT_BROKEN");
  return (
    <li className={meta ? styles.card : `${styles.card} ${styles.broken}`} data-testid={`proj-${item.id}`}>
      <button type="button" className={styles.open} disabled={!meta} onClick={() => onOpen(item.id)} data-testid="open">
        {/* shortcut: 목록 응답에 시안이 없어 썸네일은 회색 자리, 목록이 시안(또는 썸네일)을 줄 때 canvas DesignView 로 */}
        <span className={styles.thumb}>{!meta && <Icon name="warning" />}</span>
        <span className={styles.info}>
          <b id={titleId} title={name}>
            {name}
          </b>
          <small>{meta ? meta.preset.name : format("I_PROJECT_BROKEN")}</small>
          {meta && <small>{format("L_PROJECT_UPDATED", { at: when(meta.updatedAt) })}</small>}
        </span>
      </button>
      <div className={styles.actions}>
        {meta && (
          <button type="button" className={styles.btn} onClick={() => onRename(item)} aria-describedby={titleId}>
            {format("L_RENAME")}
          </button>
        )}
        <button type="button" className={`${styles.btn} ${styles.danger}`} onClick={() => onDelete(item)} aria-describedby={titleId}>
          {format("L_REMOVE")}
        </button>
      </div>
    </li>
  );
}
