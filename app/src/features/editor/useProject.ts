import { useCallback, useEffect, useRef, useState } from "react";
import { asAppError, log, presets, projects, type AppError, type Opened } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { useAutosave, type Autosave } from "./useAutosave";

export const toError = (e: unknown) => asAppError(e, "editor");

/** 열 수 없음 문구(F10 T10.7): E_FILE_BROKEN 의 파일 자리에 프로젝트 이름(내부 경로는 보이지 않음, 백엔드 로그에 있음). */
export const brokenText = (name: string) => formatError({ code: "E_FILE_BROKEN", params: { file: name } });

/** 열기 실패 문구. 없는 id(null)·손상은 E_FILE_BROKEN — 이름은 목록에서 찾고, 못 찾으면 "이 프로젝트". 그 밖은 받은 코드 그대로. */
async function openFailText(id: string, err: AppError | null): Promise<string> {
  if (err && err.code !== "E_FILE_BROKEN") return formatError(err);
  // 없는 id 는 백엔드가 성공(INFO)으로 남기므로 화면 실패는 여기서 WARN 한 줄. 손상은 백엔드가 이미 남겼다.
  if (!err) log.warn("editor projects_open E_FILE_BROKEN missing=true");
  // 이름 찾기만 실패하면 "이 프로젝트"로(목록 실패는 백엔드가, 버그는 toError 가 남긴다).
  const items = await projects.list().catch((e: unknown) => (toError(e), []));
  return brokenText(items.find((i) => i.id === id)?.meta?.name ?? format("L_EDITOR_THIS_PROJECT"));
}

type Loaded = { opened: Opened } | { error: string } | null;

/** 프로젝트 열기 + 원래 프리셋이 남았는지(presets.list). gone: null 확인 중, 목록을 못 읽으면 false(적용 때 presets.get 이 다시 본다). */
export function useProject(id: string) {
  const [loaded, setLoaded] = useState<Loaded>(null);
  const [gone, setGone] = useState<boolean | null>(null);
  // id 가 바뀌면 이전 시안을 바로 내린다 — 새 열기 결과 전까지 옛 시안이 새 id 로 편집·저장되지 않게.
  const [shownId, setShownId] = useState(id);
  if (shownId !== id) {
    setShownId(id);
    setLoaded(null);
    setGone(null);
  }
  useEffect(() => {
    let live = true;
    projects
      .open(id)
      .then((opened) => {
        if (!opened) return openFailText(id, null).then((error) => live && setLoaded({ error }));
        if (live) setLoaded({ opened });
        return presets.list().then(
          (list) => live && setGone(!list.some((p) => p.id === opened.meta.presetSourceId)),
          (e: unknown) => {
            toError(e);
            if (live) setGone(false);
          },
        );
      })
      .catch((e: unknown) => openFailText(id, toError(e)).then((error) => live && setLoaded({ error })));
    return () => {
      live = false;
    };
  }, [id]);
  // 열기·재적용 결과는 백엔드가 이미 저장했으므로 넘기지 않는다. 편집(F8) 변경은 useEditor 가 넘긴다.
  const autosave = useAutosave(id);
  const [{ run, saveNow }] = useState(() => serialize(autosave));
  return { loaded, setLoaded, gone, setGone, autosave, run, saveNow, ...useHistory(id) };
}

/**
 * autosave.run·saveNow 를 겹치지 않게 줄 세운다(재적용·AI 결과 적용·되돌리기·출력 전 저장). 앞 작업이 끝난(성공·실패) 뒤 다음을 시작한다.
 * 결과·실패는 돌려준 약속으로 부르는 쪽이 받는다 — 줄(tail)은 순서만 잇는다.
 */
function serialize(autosave: Autosave): Pick<Autosave, "run" | "saveNow"> {
  let tail: Promise<unknown> = Promise.resolve();
  const queue = <T>(op: () => Promise<T>): Promise<T> => {
    const next = tail.then(op);
    tail = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  };
  return {
    run: <T>(action: () => T | Promise<T>) => queue(() => autosave.run(action)),
    saveNow: () => queue(() => autosave.saveNow()),
  };
}

/** 어느 프로젝트의 기록인지 함께 둔다 — id 가 바뀌면 이전 기록·오류를 보이지 않게. */
type HistoryState = { id: string; history: projects.History | null; error: string | null };

/**
 * 대화 기록·되돌리기 가능 여부(F7). history null = 읽는 중(또는 못 읽음). reload 는 마지막 요청의 응답만 반영하고,
 * 실패하면 이전 기록을 둔 채 문구 한 줄(백엔드 오류는 백엔드가, 버그는 toError 가 남긴다).
 */
function useHistory(id: string) {
  const [s, setS] = useState<HistoryState | null>(null);
  const seq = useRef(0);
  const reloadHistory = useCallback(() => {
    const n = ++seq.current;
    const put = (patch: Partial<HistoryState>) =>
      n === seq.current && setS((p) => ({ id, history: p?.id === id ? p.history : null, error: null, ...patch }));
    projects.history(id).then(
      (history) => {
        if (history) return put({ history });
        log.warn("editor projects_history E_FILE_BROKEN missing=true");
        put({ error: brokenText(format("L_EDITOR_THIS_PROJECT")) });
      },
      (e: unknown) => put({ error: formatError(toError(e)) }),
    );
  }, [id]);
  useEffect(reloadHistory, [reloadHistory]);
  /** 적용(true)·되돌리기·재적용(false) 직후 — 다시 읽기 전에 버튼을 맞춘다. */
  const setCanUndo = useCallback(
    (canUndo: boolean) => setS((p) => (p?.id === id && p.history ? { ...p, history: { ...p.history, canUndo } } : p)),
    [id],
  );
  const cur = s?.id === id ? s : null;
  return { history: cur?.history ?? null, historyError: cur?.error ?? null, reloadHistory, setCanUndo };
}
