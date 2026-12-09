import { useEffect, useState } from "react";
import { asAppError, log, presets, projects, type AppError, type Opened } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { useAutosave } from "./useAutosave";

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
  return { loaded, setLoaded, gone, setGone, autosave };
}
