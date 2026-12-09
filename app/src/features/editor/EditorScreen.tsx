import { useEffect, useId, useState } from "react";
import { DesignView, useFontDeps, useLayouts, type FontSource, type LayoutDeps } from "../../canvas";
import type { Design, ProjectMeta } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, presets, projects, type Opened } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { Modal } from "../../ui/Modal";
import { SaveTemplateDialog } from "./SaveTemplateDialog";
import { useAutosave } from "./useAutosave";
import styles from "./Editor.module.css";

/** 편집 화면 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "editor"))),
  layout: fonts.layout,
  assetUrl,
};

const toError = (e: unknown) => asAppError(e, "editor");

/** 열 수 없음 문구(F10 T10.7): E_FILE_BROKEN 의 파일 자리에 프로젝트 이름(내부 경로는 보이지 않음, 백엔드 로그에 있음). */
const brokenText = (name: string) => formatError({ code: "E_FILE_BROKEN", params: { file: name } });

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
function useProject(id: string) {
  const [loaded, setLoaded] = useState<Loaded>(null);
  const [gone, setGone] = useState<boolean | null>(null);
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
  return { loaded, setLoaded, gone, setGone };
}

/** 시안 읽기 전용 보기. 이미지는 그 프로젝트 영역의 자산. */
function Canvas({ design, deps, projectId, label }: { design: Design; deps: LayoutDeps; projectId: string; label: string }) {
  const { layouts, error } = useLayouts(design, deps);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn("editor canvas E_FONT_LOAD");
  }, [error]);
  return <DesignView design={design} layouts={layouts} urlOf={(key) => assetUrl(`project/${projectId}`, key)} label={label} />;
}

type ReapplyProps = { id: string; meta: ProjectMeta; onDone: (o: Opened) => void; onGone: () => void; onClose: () => void };

/** 최신 프리셋 다시 적용 확인창(F10 #reapplyPreset). 확인 뒤 presets.get → projects.reapply, 실패는 적용 버튼 근처에. */
function ReapplyDialog({ id, meta, onDone, onGone, onClose }: ReapplyProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fail = (text: string) => {
    setError(text);
    setBusy(false);
  };
  const confirm = () => {
    setBusy(true);
    setError(null);
    presets
      .get(meta.presetSourceId)
      .then((latest) => {
        if (!latest) return onGone();
        return projects.reapply(id, latest).then((result) => {
          if (result) return onDone(result);
          log.warn("editor projects_reapply E_FILE_BROKEN missing=true");
          fail(brokenText(meta.name));
        });
      })
      .catch((e: unknown) => fail(formatError(toError(e))));
  };
  return (
    <Modal title={format("L_EDITOR_REAPPLY")} onClose={busy ? () => {} : onClose} testId="reapplyDlg">
      <p className={styles.body}>{format("I_EDITOR_REAPPLY_CONFIRM", { name: meta.preset.name })}</p>
      {error && (
        <p className={styles.err} role="alert">
          {error}
        </p>
      )}
      <div className={styles.row}>
        <button type="button" className={styles.btn} onClick={onClose} disabled={busy}>
          {format("L_CANCEL")}
        </button>
        <button type="button" className={styles.primary} onClick={confirm} disabled={busy}>
          {format("L_APPLY")}
        </button>
      </div>
    </Modal>
  );
}

/** 여는 중(error 없음) 또는 열기 실패. */
function NotOpen({ title, error }: { title: string; error?: string }) {
  return (
    <div className={styles.screen}>
      <div className={styles.bar}>
        <h1>{title}</h1>
      </div>
      {error ? (
        <div className={styles.fail} role="alert">
          <p>{format("I_EDITOR_OPEN_FAILED")}</p>
          <p className={styles.err}>{error}</p>
        </div>
      ) : (
        <p className={`${styles.fail} ${styles.notice}`} role="status">
          {format("I_EDITOR_LOADING")}
        </p>
      )}
    </div>
  );
}

/** 편집 화면 자리(단계 4): 열린 프로젝트 시안 보기·최신 프리셋 다시 적용·내 템플릿 저장. 편집 도구는 다음 단계. */
export function EditorScreen({ title, projectId = "" }: ScreenProps) {
  const { loaded, setLoaded, gone, setGone } = useProject(projectId);
  // 열기·재적용 결과는 백엔드가 이미 저장했으므로 넘기지 않는다. 시안을 바꾸는 편집(F8)이 생기면 그 변경을 넘긴다.
  useAutosave(projectId);
  const deps = useFontDeps(fontSource);
  const [dialog, setDialog] = useState<"reapply" | "template" | null>(null);
  const [notice, setNotice] = useState("");
  const hintId = useId();
  const close = () => setDialog(null);

  if (!loaded || "error" in loaded) return <NotOpen title={title} error={loaded?.error} />;

  const { meta, design } = loaded.opened;
  const done = (text: string) => {
    close();
    setNotice(text);
  };
  return (
    <div className={styles.screen}>
      <div className={styles.bar}>
        <h1>{meta.name}</h1>
        <small>{format("L_EDITOR_PRESET", { name: meta.preset.name, w: design.canvas.w, h: design.canvas.h })}</small>
        <button
          type="button"
          className={styles.btn}
          onClick={() => setDialog("reapply")}
          disabled={gone !== false}
          aria-describedby={gone ? hintId : undefined}
          data-testid="reapplyPreset"
        >
          {format("L_EDITOR_REAPPLY")}
        </button>
        <button type="button" className={styles.btn} onClick={() => setDialog("template")} data-testid="saveTpl">
          {format("L_EDITOR_SAVE_TEMPLATE")}
        </button>
      </div>
      <div className={styles.messages}>
        {gone && (
          <p id={hintId} className={styles.notice}>
            {format("I_EDITOR_PRESET_GONE")}
          </p>
        )}
        <p className={styles.notice} role="status">
          {notice}
        </p>
      </div>
      <div className={styles.stage} data-testid="canvas">
        {deps && <Canvas design={design} deps={deps} projectId={projectId} label={meta.name} />}
      </div>
      {dialog === "reapply" && (
        <ReapplyDialog
          id={projectId}
          meta={meta}
          onDone={(opened) => {
            setLoaded({ opened });
            done(format("I_EDITOR_REAPPLIED"));
          }}
          onGone={() => {
            setGone(true);
            close();
          }}
          onClose={close}
        />
      )}
      {dialog === "template" && (
        <SaveTemplateDialog
          design={design}
          onSaved={(name) => done(format("I_EDITOR_TEMPLATE_SAVED", { name }))}
          onClose={close}
          toError={toError}
        />
      )}
    </div>
  );
}
