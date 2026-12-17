import { useCallback, useEffect, useRef, useState } from "react";
import { asAppError, projects, type ListItem } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { ProjectCard } from "./ProjectCard";
import { useThumbDeps } from "./ProjectThumb";
import { Icon } from "../../ui/Icon";
import { Modal } from "../../ui/Modal";
import { RenameDialog } from "./RenameDialog";
import { NoMatch, ProjectFilter, useProjectFilter } from "./ProjectFilter";
import styles from "./Projects.module.css";

const toError = (e: unknown) => asAppError(e, "projects");

/** 목록 읽기. items null = 불러오는 중(또는 첫 읽기 실패). 순서는 백엔드 그대로(최신 순, 손상은 맨 뒤). */
function useProjectList() {
  const [items, setItems] = useState<ListItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const reload = useCallback(() => {
    projects
      .list()
      .then((list) => {
        setItems(list);
        setError(null);
      })
      .catch((e: unknown) => setError(formatError(toError(e))));
  }, []);
  useEffect(reload, [reload]);
  return { items, error, reload };
}

type DeleteProps = { item: ListItem; onDone: () => void; onClose: () => void };

/** 삭제 확인(#delDlg). 확인 뒤에만 projects.remove, 실패는 삭제 버튼 근처에 보이고 창은 그대로. */
function DeleteDialog({ item, onDone, onClose }: DeleteProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const confirm = () => {
    setBusy(true);
    setError(null);
    projects
      .remove(item.id)
      .then(onDone)
      .catch((e: unknown) => {
        setError(formatError(toError(e)));
        setBusy(false);
      });
  };
  return (
    <Modal title={format("L_PROJECT_DELETE_TITLE")} onClose={busy ? () => {} : onClose} testId="delDlg">
      <div>
        <p className={styles.delName}>{item.meta ? item.meta.name : format("L_PROJECT_BROKEN")}</p>
        <p>{format("I_PROJECT_DELETE")}</p>
        <p>{format("I_PROJECT_DELETE_KEEP")}</p>
      </div>
      {error && (
        <p className={styles.err} role="alert">
          {error}
        </p>
      )}
      <div className={styles.row}>
        <button type="button" className={styles.btn} onClick={onClose} disabled={busy}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={`${styles.btn} ${styles.danger}`} onClick={confirm} disabled={busy}>
          {format("L_REMOVE")}
        </button>
      </div>
    </Modal>
  );
}

type Dialog = { kind: "rename" | "delete"; item: ListItem } | null;

/** 프로젝트 목록 화면(F10): 새 시안 만들기 → 생성 화면, 카드 → 편집 화면, 이름 변경·삭제 확인창. */
export function ProjectsScreen({ title, navigate }: ScreenProps) {
  const { items, error, reload } = useProjectList();
  const { shown, clear, bar } = useProjectFilter(items);
  const deps = useThumbDeps();
  const [dialog, setDialog] = useState<Dialog>(null);
  const close = () => setDialog(null);
  const done = () => {
    close();
    reload();
  };
  const open = dialog?.item;
  const listRef = useRef<HTMLUListElement>(null);
  const newRef = useRef<HTMLButtonElement>(null);
  /** 삭제 뒤 다시 읽은 목록에서 포커스할 카드 id(null = 새 시안 만들기, undefined = 할 일 없음). */
  const focusAfter = useRef<string | null | undefined>(undefined);
  const removed = () => {
    const i = shown && open ? shown.indexOf(open) : -1;
    focusAfter.current = (shown?.[i + 1] ?? shown?.[i - 1])?.id ?? null;
    done();
  };
  // 지운 카드 자리: 다음 카드(없으면 이전)의 첫 사용 가능 버튼(손상 카드는 더 보기), 카드가 없으면 새 시안 만들기.
  useEffect(() => {
    if (focusAfter.current === undefined) return;
    const id = focusAfter.current;
    focusAfter.current = undefined;
    const target = id && listRef.current?.querySelector<HTMLElement>(`[data-testid="proj-${id}"] button:enabled`);
    (target || newRef.current)?.focus();
  }, [items]);

  return (
    <div className={styles.screen}>
      <div className={styles.head}>
        <h1>{title}</h1>
        <ProjectFilter {...bar} />
        <button type="button" className={styles.primary} onClick={() => navigate("generate")} data-testid="newProj" ref={newRef}>
          <Icon name="plus" />
          {format("L_HOME_NEW")}
        </button>
      </div>
      <div className={styles.body}>
        {error && (
          <div className={styles.fail} role="alert">
            <p>{format("I_PROJECTS_LIST_FAILED")}</p>
            <p className={styles.err}>{error}</p>
            <button type="button" className={styles.btn} onClick={reload}>
              {format("L_PROJECTS_RELOAD")}
            </button>
          </div>
        )}
        {!items && !error && <p role="status">{format("I_PROJECTS_LOADING")}</p>}
        {items?.length === 0 && (
          <div className={styles.empty}>
            <Icon name="projects" />
            <h2>{format("I_PROJECTS_EMPTY")}</h2>
            <p>{format("I_PROJECTS_EMPTY_HINT")}</p>
          </div>
        )}
        {items && items.length > 0 && shown?.length === 0 && <NoMatch onClear={clear} />}
        {shown && shown.length > 0 && (
          <ul className={styles.list} data-testid="projList" ref={listRef}>
            {shown.map((item) => (
              <ProjectCard
                key={item.id}
                item={item}
                deps={deps}
                onOpen={(id) => navigate("editor", id)}
                onRename={(it) => setDialog({ kind: "rename", item: it })}
                onDelete={(it) => setDialog({ kind: "delete", item: it })}
              />
            ))}
          </ul>
        )}
      </div>
      {dialog?.kind === "rename" && open?.meta && (
        <RenameDialog id={open.id} name={open.meta.name} onDone={done} onClose={close} toError={toError} />
      )}
      {dialog?.kind === "delete" && open && <DeleteDialog item={open} onDone={removed} onClose={close} />}
    </div>
  );
}
