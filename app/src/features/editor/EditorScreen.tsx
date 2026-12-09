import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { useFontDeps, type FontSource, type LayoutDeps } from "../../canvas";
import type { Canvas, ProjectMeta } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, type Opened } from "../../ipc";
import { format } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { LayersList } from "./LayersList";
import { PropsPanel } from "./PropsPanel";
import { NotOpen, ReapplyDialog } from "./ReapplyDialog";
import { SaveTemplateDialog } from "./SaveTemplateDialog";
import { Stage } from "./Stage";
import type { Autosave } from "./useAutosave";
import { useEditor } from "./useEditor";
import { toError, useProject } from "./useProject";
import styles from "./Editor.module.css";

/** 가운데 칸 안쪽 여백 합(CSS .stage padding 24 × 2). */
const STAGE_PAD = 48;

/** 가운데 칸에 시안 전체가 보이는 배율. ResizeObserver 첫 알림이 그리기 전에 온다. 칸 크기가 0 이면(숨김) 이전 값. */
function useFitScale({ w, h }: Pick<Canvas, "w" | "h">) {
  const ref = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  useLayoutEffect(() => {
    const box = ref.current!;
    const ro = new ResizeObserver(() => {
      const s = Math.min((box.clientWidth - STAGE_PAD) / w, (box.clientHeight - STAGE_PAD) / h);
      if (s > 0) setScale(s);
    });
    ro.observe(box);
    return () => ro.disconnect();
  }, [w, h]);
  return [ref, scale] as const;
}

type WorkProps = { editor: ReturnType<typeof useEditor>; families: fonts.FontFamily[] | null; projectId: string; meta: ProjectMeta };

/** 3단 배치(F8, 목업 #left·#stage·#propsPane): 왼쪽 요소 목록, 가운데 캔버스, 오른쪽 속성. */
function Workspace({ editor: { state, dispatch, layouts, error }, families, projectId, meta }: WorkProps) {
  const { design, selected } = state;
  const [stageRef, scale] = useFitScale(design.canvas);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn("editor canvas E_FONT_LOAD");
  }, [error]);
  const el = design.elements.find((e) => e.id === selected) ?? null;
  const select = (id: string | null) => dispatch({ type: "select", id });
  return (
    <div className={styles.work}>
      <div className={styles.left}>
        <LayersList elements={design.elements} selected={selected} onSelect={select} />
      </div>
      <div ref={stageRef} className={styles.stage} data-testid="canvas">
        <Stage
          design={design}
          layouts={layouts}
          urlOf={(key) => assetUrl(`project/${projectId}`, key)}
          label={meta.name}
          safeMargin={meta.preset.safeMargin}
          selectedId={selected}
          scale={scale}
          onSelect={select}
          onMove={(id, x, y) => dispatch({ type: "move", id, x, y })}
        />
      </div>
      <div className={styles.right}>
        <PropsPanel
          element={el}
          families={families}
          layouts={layouts}
          onChange={(value) => el && dispatch({ type: "setProp", id: el.id, value })}
        />
      </div>
    </div>
  );
}

/** 편집 화면(F8·F10): 열린 프로젝트를 편집·자동 저장, 최신 프리셋 다시 적용·내 템플릿 저장. 폰트 목록이 오면 그린다. */
export function EditorScreen({ title, projectId = "" }: ScreenProps) {
  const { loaded, setLoaded, gone, setGone, autosave } = useProject(projectId);
  const [families, setFamilies] = useState<fonts.FontFamily[] | null>(null);
  // 폰트 목록 한 번으로 레이아웃 의존과 속성 패널 목록을 함께 채운다. AppError 가 아닌 실패(버그)만 E_IPC 로 한 줄(D6-1).
  const [fontSource] = useState<FontSource>(() => ({
    list: () =>
      fonts.list().then(
        (list) => {
          setFamilies(list);
          return list;
        },
        (e) => Promise.reject(asAppError(e, "fonts_list", "editor")),
      ),
    layout: fonts.layout,
    assetUrl,
  }));
  const deps = useFontDeps(fontSource);

  if (!loaded || "error" in loaded) return <NotOpen title={title} error={loaded?.error} />;
  if (!deps) return <NotOpen title={title} />;
  const body = { opened: loaded.opened, projectId, deps, families, autosave, gone, setGone };
  return <EditorBody {...body} onReapplied={(opened) => setLoaded({ opened })} />;
}

type BodyProps = {
  opened: Opened;
  projectId: string;
  deps: LayoutDeps;
  families: fonts.FontFamily[] | null;
  autosave: Autosave;
  gone: boolean | null;
  setGone: (gone: boolean) => void;
  onReapplied: (opened: Opened) => void;
};

function EditorBody({ opened, projectId, deps, families, autosave, gone, setGone, onReapplied }: BodyProps) {
  const editor = useEditor(opened.design, deps, autosave);
  const [dialog, setDialog] = useState<"reapply" | "template" | null>(null);
  const [notice, setNotice] = useState("");
  const hintId = useId();
  const close = () => setDialog(null);

  const { meta } = opened;
  const { design } = editor.state;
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
      <Workspace editor={editor} families={families} projectId={projectId} meta={meta} />
      {dialog === "reapply" && (
        <ReapplyDialog
          id={projectId}
          meta={meta}
          run={autosave.run}
          onDone={(next) => {
            onReapplied(next);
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
