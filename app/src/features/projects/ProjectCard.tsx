import type { LayoutDeps } from "../../canvas";
import type { ListItem } from "../../ipc";
import { formatDateTime } from "../../ui/format";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { useMenuButton } from "../../ui/useMenuButton";
import { ProjectThumb } from "./ProjectThumb";
import styles from "./Projects.module.css";

type Props = {
  item: ListItem;
  /** 썸네일 레이아웃 의존(화면이 `useThumbDeps` 로 한 번). */
  deps: LayoutDeps | null;
  onOpen: (id: string) => void;
  onRename: (item: ListItem) => void;
  onDelete: (item: ListItem) => void;
};

/** 프로젝트 카드(#projList 한 칸). 손상(meta 없음)은 "열 수 없음"·열기 비활성·더 보기 메뉴에 삭제만. */
export function ProjectCard({ item, deps, onOpen, onRename, onDelete }: Props) {
  const { meta } = item;
  const name = meta ? meta.name : format("L_PROJECT_BROKEN");
  const m = useMenuButton(false);
  const label = format("L_ITEM_MORE", { name });
  return (
    <li className={meta ? styles.card : `${styles.card} ${styles.broken}`} data-testid={`proj-${item.id}`}>
      <button type="button" className={styles.open} disabled={!meta} onClick={() => onOpen(item.id)} data-testid="open">
        <span className={styles.thumb} aria-hidden="true" data-testid="thumb">
          {meta ? <ProjectThumb id={item.id} label={name} deps={deps} /> : <Icon name="warning" />}
        </span>
        <span className={styles.info}>
          <b title={name}>{name}</b>
          <small>{meta ? meta.preset.name : format("I_PROJECT_BROKEN")}</small>
          {meta && <small>{format("L_PROJECT_UPDATED", { at: formatDateTime(meta.updatedAt) })}</small>}
        </span>
      </button>
      <div className={styles.moreAt}>
        <div {...m.wrapProps}>
          <button {...m.buttonProps} className={`${styles.btn} ${styles.icon}`} aria-label={label}>
            <Icon name="dots" />
          </button>
          {m.open && (
            <ul {...m.menuProps} aria-label={label}>
              {meta && (
                <li role="none">
                  <button type="button" role="menuitem" onClick={m.pick(() => onRename(item))}>
                    {format("L_RENAME")}
                  </button>
                </li>
              )}
              <li role="none">
                <button type="button" role="menuitem" className={styles.danger} onClick={m.pick(() => onDelete(item))}>
                  {format("L_REMOVE")}
                </button>
              </li>
            </ul>
          )}
        </div>
      </div>
    </li>
  );
}
