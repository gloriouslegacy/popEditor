import { useCallback, useEffect, useRef, useState } from "react";
import { log, projects, toAppError, type AppError, type ListItem } from "../../ipc";
import type { ProjectMeta } from "../../domain";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import styles from "./Home.module.css";

const MAX = 3;

type Recent = { id: string; meta: ProjectMeta };

// shortcut: features/projects 의 toError·when 을 복사(다른 feature 내부 import 금지), 세 번째 쓰임이 생기면 ui 로 공용화
/** ipc 실패를 AppError 로. AppError 가 아닌 값(버그)은 E_IPC 로 보이고 앱 로그에 한 줄(D6-1, 백엔드 오류는 백엔드가 이미 남김). */
function toError(e: unknown): AppError {
  const err = toAppError(e, "projects");
  if (err !== e) log.error("projects E_IPC");
  return err;
}

/** RFC3339(저장한 컴퓨터의 로컬 오프셋)의 날짜·분까지를 그대로 `YYYY-MM-DD HH:MM` 으로. */
const when = (rfc3339: string) => rfc3339.slice(0, 16).replace("T", " ");

/** 목록 앞에서 손상(meta 없음)을 뺀 최대 3개. 순서는 백엔드 그대로(수정 시각 최신 순). items null = 불러오는 중. */
function useRecent() {
  const [items, setItems] = useState<Recent[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const reload = useCallback(() => {
    projects
      .list()
      .then((list) => {
        setItems(list.filter((it: ListItem): it is Recent => it.meta !== null).slice(0, MAX));
        setError(null);
      })
      .catch((e: unknown) => setError(formatError(toError(e))));
  }, []);
  useEffect(reload, [reload]);
  return { items, error, reload };
}

/** 홈의 최근 프로젝트(명세 공통 "홈"·F10). 누르면 projects.open 으로 먼저 확인하고, 손상·없음이면 홈에 머물며 E_FILE_BROKEN. */
export function RecentProjects({ navigate }: Pick<ScreenProps, "navigate">) {
  const { items, error, reload } = useRecent();
  const [opening, setOpening] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);
  // 여는 중에 다른 화면으로 가면 늦은 응답으로 navigate·setState 하지 않는다.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const open = ({ id, meta }: Recent) => {
    setOpening(true);
    setOpenError(null);
    const broken = formatError({ code: "E_FILE_BROKEN", params: { file: meta.name } });
    projects
      .open(id)
      .then((opened) => {
        if (!mounted.current) return;
        if (opened) return navigate("editor", id);
        setOpenError(broken);
        setOpening(false);
      })
      .catch((e: unknown) => {
        const err = toError(e);
        if (!mounted.current) return;
        setOpenError(err.code === "E_FILE_BROKEN" ? broken : formatError(err));
        setOpening(false);
      });
  };

  return (
    <section>
      <div className={styles.head}>
        <h2>{format("L_HOME_RECENT")}</h2>
        <button type="button" className={styles.link} onClick={() => navigate("projects")}>
          {format("L_PROJECTS_ALL")}
        </button>
      </div>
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
      {items?.length === 0 && <p className={styles.dim}>{format("I_HOME_RECENT_EMPTY")}</p>}
      {openError && (
        <p className={styles.err} role="alert">
          {openError}
        </p>
      )}
      {items && items.length > 0 && (
        <ul className={styles.recent} data-testid="recent">
          {items.map((item) => (
            <li key={item.id}>
              <button type="button" className={styles.card} disabled={opening} onClick={() => open(item)} data-testid={`recent-${item.id}`}>
                {/* shortcut: 목록 응답에 시안이 없어 썸네일은 회색 자리(프로젝트 화면과 같게), 목록이 시안(또는 썸네일)을 줄 때 canvas DesignView 로 */}
                <span className={styles.thumb} />
                <span className={styles.info}>
                  <b title={item.meta.name}>{item.meta.name}</b>
                  <small>{item.meta.preset.name}</small>
                  <small>{format("L_PROJECT_UPDATED", { at: when(item.meta.updatedAt) })}</small>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
