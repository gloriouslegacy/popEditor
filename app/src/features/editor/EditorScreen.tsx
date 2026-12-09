import { useEffect, useId, useState } from "react";
import { DesignView, useFontDeps, useLayouts, type FontSource, type LayoutDeps } from "../../canvas";
import type { Design } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log } from "../../ipc";
import { format } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { NotOpen, ReapplyDialog } from "./ReapplyDialog";
import { SaveTemplateDialog } from "./SaveTemplateDialog";
import { toError, useProject } from "./useProject";
import styles from "./Editor.module.css";

/** 편집 화면 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "editor"))),
  layout: fonts.layout,
  assetUrl,
};

/** 시안 읽기 전용 보기. 이미지는 그 프로젝트 영역의 자산. */
function Canvas({ design, deps, projectId, label }: { design: Design; deps: LayoutDeps; projectId: string; label: string }) {
  const { layouts, error } = useLayouts(design, deps);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn("editor canvas E_FONT_LOAD");
  }, [error]);
  return <DesignView design={design} layouts={layouts} urlOf={(key) => assetUrl(`project/${projectId}`, key)} label={label} />;
}

/** 편집 화면 자리(단계 4): 열린 프로젝트 시안 보기·최신 프리셋 다시 적용·내 템플릿 저장. 편집 도구는 다음 단계. */
export function EditorScreen({ title, projectId = "" }: ScreenProps) {
  const { loaded, setLoaded, gone, setGone } = useProject(projectId);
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
