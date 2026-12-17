import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useFontDeps, type FontSource, type LayoutDeps } from "../../canvas";
import type { Canvas, Design, ProjectMeta } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, type Opened } from "../../ipc";
import { format } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { ChatColumn, OverwriteConfirm, useAiEdit } from "./ChatColumn";
import { UndoDialog } from "./EditConfirm";
import { EditorToolbar } from "./EditorToolbar";
import { LayersList } from "./LayersList";
import { PropsPanel, type FontLock } from "./PropsPanel";
import { NotOpen, ReapplyDialog } from "./ReapplyDialog";
import { SaveTemplateDialog } from "./SaveTemplateDialog";
import { Stage } from "./Stage";
import type { Autosave } from "./useAutosave";
import { useEditor } from "./useEditor";
import { useEditorDialogs, type Dialog } from "./useEditorDialogs";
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

type WorkProps = {
  editor: ReturnType<typeof useEditor>;
  families: fonts.FontFamily[] | null;
  reloadFonts: () => Promise<void>;
  projectId: string;
  meta: ProjectMeta;
  chat: ReactNode;
  side: boolean;
  sideId: string;
  fontLock: FontLock;
};

/**
 * 3단 배치(F7·F8·F21): 왼쪽 AI 대화, 가운데 캔버스, 오른쪽 `편집` 패널(요소 목록 위·속성 아래).
 * 편집 패널을 접으면 그 열이 0 이 되고, 넓어진 캔버스 칸을 ResizeObserver 가 알려 맞춤 배율을 다시 잰다.
 */
function Workspace({ editor: { state, dispatch, layouts, error }, families, reloadFonts, projectId, meta, chat, side, sideId, fontLock }: WorkProps) {
  const { design, selected } = state;
  const [stageRef, scale] = useFitScale(design.canvas);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn("editor canvas E_FONT_LOAD");
  }, [error]);
  const el = design.elements.find((e) => e.id === selected) ?? null;
  const select = (id: string | null) => dispatch({ type: "select", id });
  return (
    <div className={side ? styles.work : `${styles.work} ${styles.noside}`}>
      <div className={styles.left}>{chat}</div>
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
      <aside id={sideId} className={styles.right} hidden={!side} aria-label={format("L_EDITOR_SIDE")}>
        <LayersList elements={design.elements} selected={selected} onSelect={select} />
        <PropsPanel
          element={el}
          families={families}
          layouts={layouts}
          onChange={(value) => el && dispatch({ type: "setProp", id: el.id, value })}
          onFontsChanged={reloadFonts}
          lock={fontLock}
        />
      </aside>
    </div>
  );
}

/** 편집 화면(F7·F8·F10): 열린 프로젝트를 편집·자동 저장, AI 대화 수정·되돌리기, 최신 프리셋 다시 적용·내 템플릿 저장. 폰트 목록이 오면 그린다. */
export function EditorScreen({ title, projectId = "", navigate, openSettings }: ScreenProps) {
  const project = useProject(projectId);
  const { loaded } = project;
  const [families, setFamilies] = useState<fonts.FontFamily[] | null>(null);
  const listSeq = useRef(0);
  // 폰트 목록 한 번으로 레이아웃 의존과 속성 패널 목록을 함께 채운다. AppError 가 아닌 실패(버그)만 E_IPC 로 한 줄(D6-1).
  // 겹치면 useFontDeps 처럼 마지막 호출만 패널에 반영한다 — 늦게 온 옛 목록이 캔버스와 어긋나지 않게.
  const [fontSource] = useState<FontSource>(() => ({
    list: () => {
      const n = ++listSeq.current;
      return fonts.list().then(
        (list) => {
          if (n === listSeq.current) setFamilies(list);
          return list;
        },
        (e) => Promise.reject(asAppError(e, "fonts_list", "editor")),
      );
    },
    layout: fonts.layout,
    assetUrl,
  }));
  const deps = useFontDeps(fontSource);
  // 캔버스 의존과 속성 패널 목록을 함께 다시 읽는다. 실패면 둘 다 앞 목록을 그대로 두고, 약속은 거부하지 않는다.
  const reloadFonts = async () => deps?.reload().catch((e: AppError) => log.warn(`editor fonts_list reload kept previous code=${e.code}`));

  if (!loaded || "error" in loaded) return <NotOpen title={title} error={loaded?.error} />;
  if (!deps) return <NotOpen title={title} />;
  return (
    <EditorBody
      opened={loaded.opened}
      projectId={projectId}
      deps={deps}
      families={families}
      reloadFonts={reloadFonts}
      project={project}
      navigate={navigate}
      openSettings={openSettings}
    />
  );
}

type BodyProps = {
  opened: Opened;
  projectId: string;
  deps: LayoutDeps;
  families: fonts.FontFamily[] | null;
  reloadFonts: () => Promise<void>;
  project: ReturnType<typeof useProject>;
  navigate: ScreenProps["navigate"];
  openSettings: ScreenProps["openSettings"];
};

/** 작업 중(AI 수정)에는 되돌리기·재적용을 끈다(F7, 보내기는 ChatPane 이 끈다). 되돌리기는 기록의 canUndo 일 때만. */
function EditorBody({ opened, projectId, deps, families, reloadFonts, project, navigate, openSettings }: BodyProps) {
  const { autosave, run, saveNow, gone, history, historyError, setCanUndo, reloadHistory } = project;
  const editor = useEditor(opened.design, deps, autosave);
  const { meta } = opened;
  const ai = useAiEdit({ projectId, meta, editor, run, setCanUndo, reloadHistory });
  const { dialog, open, notice, handlers } = useEditorDialogs(editor, project, ai.partial);
  const hintId = useId();
  const sideId = useId();
  const [side, setSide] = useState(true);
  const [leaving, setLeaving] = useState(false);
  // 도구 줄 빠른 서식과 속성 패널이 같은 잠금을 써야 PC 폰트 복사가 겹치거나 그 사이 굵기·크기가 바뀌지 않는다.
  const fontLock = useState(false);
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    return () => void (live.current = false);
  }, []);
  const { design, selected } = editor.state;
  const el = design.elements.find((e) => e.id === selected);
  // 대기 저장을 끝낸 뒤 이동(출력 화면이 옛 시안을 읽지 않게). 저장 중 다른 화면으로 갔으면 아무것도 하지 않는다.
  // 실패는 자동 저장이 상태줄에 보이고 재시도한다 — 여기서는 머물고 버튼만 다시 켠다.
  const toExport = () => {
    setLeaving(true);
    saveNow().then(
      () => live.current && navigate("export"),
      () => live.current && setLeaving(false),
    );
  };
  const chat = (
    <ChatColumn
      ai={ai}
      entries={history?.chat ?? []}
      lastProvider={meta.lastProvider ?? null}
      hasImage={design.elements.some((e) => e.kind === "image")}
      onOpenSettings={() => navigate("settings")}
      onOpenSkills={() => openSettings?.("skills")}
    />
  );
  return (
    <div className={styles.screen}>
      <EditorToolbar
        meta={meta}
        canvas={design.canvas}
        canUndo={!!history?.canUndo}
        busy={ai.busy}
        gone={gone}
        hintId={hintId}
        leaving={leaving}
        open={open}
        onExport={toExport}
        side={side}
        sideId={sideId}
        onSide={() => setSide((s) => !s)}
        text={el?.kind === "text" ? el : null}
        families={families}
        onProp={(value) => el && editor.dispatch({ type: "setProp", id: el.id, value })}
        onFontsChanged={reloadFonts}
        fontLock={fontLock}
      />
      <div className={styles.messages}>
        {gone && (
          <p id={hintId} className={styles.notice}>
            {format("I_EDITOR_PRESET_GONE")}
          </p>
        )}
        {[historyError, ai.error].map((text, i) => text && <p key={i} className={styles.err} role="alert">{text}</p>)}
        <p className={styles.notice} role="status">
          {notice}
        </p>
      </div>
      <Workspace editor={editor} families={families} reloadFonts={reloadFonts} projectId={projectId} meta={meta} chat={chat} side={side} sideId={sideId} fontLock={fontLock} />
      <Dialogs dialog={dialog} projectId={projectId} meta={meta} design={design} run={run} {...handlers} />
      <OverwriteConfirm ai={ai} />
    </div>
  );
}

type DialogsProps = {
  dialog: Dialog;
  projectId: string;
  meta: ProjectMeta;
  design: Design;
  run: Autosave["run"];
  close: () => void;
  /** 창을 닫고 알림 줄에 문구. */
  done: (text: string) => void;
  onUndone: (design: Design) => void;
  /** 재적용 결과(백엔드가 되돌리기를 지웠다). */
  onReapplied: (opened: Opened) => void;
  onGone: () => void;
};

/** 상단 막대 버튼의 확인창들. 결과는 모두 백엔드가 이미 저장했다(자동 저장 안 함). */
function Dialogs({ dialog, projectId, meta, design, run, close, done, onUndone, onReapplied, onGone }: DialogsProps) {
  if (dialog === "undo") {
    const onDone = (next: Design) => {
      onUndone(next);
      done(format("I_EDIT_UNDONE"));
    };
    return <UndoDialog id={projectId} name={meta.name} run={run} onDone={onDone} onClose={close} />;
  }
  if (dialog === "reapply") {
    const onDone = (next: Opened) => {
      onReapplied(next);
      done(format("I_EDITOR_REAPPLIED"));
    };
    const gone = () => {
      onGone();
      close();
    };
    return <ReapplyDialog id={projectId} meta={meta} run={run} onDone={onDone} onGone={gone} onClose={close} />;
  }
  if (dialog === "template") {
    const onSaved = (name: string) => done(format("I_EDITOR_TEMPLATE_SAVED", { name }));
    return <SaveTemplateDialog design={design} onSaved={onSaved} onClose={close} toError={toError} />;
  }
  return null;
}
