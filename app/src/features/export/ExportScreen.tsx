import { useEffect, useId, useState } from "react";
import { DesignView, useFontDeps, useLayouts, type FontSource, type LayoutDeps } from "../../canvas";
import type { Design } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, projects, type ExportFolder } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { NoProject } from "../../ui/NoProject";
import { FileList } from "./FileList";
import { FormatPicker } from "./FormatPicker";
import { OutputFields } from "./OutputFields";
import { PrintButton, PrintPanel } from "./PrintPanel";
import { useExport } from "./useExport";
import { usePrint } from "./usePrint";
import { WarnConfirm } from "./WarnConfirm";
import styles from "./Export.module.css";

/** 미리보기 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "export"))),
  layout: fonts.layout,
  assetUrl,
};

/** 미리보기가 대체 폰트 여부를 알게 되면 부른다(확인창 경고). 시안을 못 열면 false — 판정할 글자가 없다. */
type OnFallback = (fallback: boolean) => void;

/** projects.open 의 시안. 여는 중·실패·없음은 null, 화면을 떠난 뒤 온 응답은 버린다. */
function usePreviewDesign(projectId: string, onFallback: OnFallback): Design | null {
  const [design, setDesign] = useState<Design | null>(null);
  useEffect(() => {
    let live = true;
    projects.open(projectId).then(
      (opened) => {
        if (!live) return;
        if (opened) setDesign(opened.design);
        else onFallback(false);
      },
      // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 미리보기는 빈 칸 그대로.
      (e: unknown) => {
        asAppError(e, "projects_open", "export");
        if (live) onFallback(false);
      },
    );
    return () => {
      live = false;
    };
  }, [projectId, onFallback]);
  return design;
}

type DrawnProps = { projectId: string; label: string; design: Design; deps: LayoutDeps; onFallback: OnFallback };

function Drawn({ projectId, label, design, deps, onFallback }: DrawnProps) {
  const { layouts, error } = useLayouts(design, deps);
  // 대체 폰트 판정은 생성 카드와 같은 식(레이아웃 하나라도 fallback). 글자 요소마다 결과가 오거나 실패하면 판정한다.
  const texts = design.elements.filter((e) => e.kind === "text").length;
  const known = error !== null || Object.keys(layouts).length === texts;
  const fallback = Object.values(layouts).some((l) => l?.fallback);
  useEffect(() => {
    if (known) onFallback(fallback);
  }, [known, fallback, onFallback]);
  // AppError 는 이미 남겨졌다. 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄, 글자 없이 그린다.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn("export preview E_FONT_LOAD");
  }, [error]);
  return <DesignView design={design} layouts={layouts} urlOf={(key) => assetUrl(`project/${projectId}`, key)} label={label} />;
}

/** 시안 미리보기(편집기와 같은 canvas 그리기). 여는 중·실패면 빈 칸. */
function Preview({ projectId, label, onFallback }: { projectId: string; label: string; onFallback: OnFallback }) {
  const design = usePreviewDesign(projectId, onFallback);
  const deps = useFontDeps(fontSource);
  return (
    <div className={styles.stage} data-testid="preview">
      {design && deps && <Drawn projectId={projectId} label={label} design={design} deps={deps} onFallback={onFallback} />}
    </div>
  );
}

type FolderProps = { folder: ExportFolder; error: AppError | null; disabled: boolean; onPick: () => void };

/** 저장 폴더 줄: 경로, 마지막 폴더가 사라져 기본 폴더로 되돌렸으면 안내, 폴더 고르기 실패는 이 줄 아래. */
function FolderRow({ folder, error, disabled, onPick }: FolderProps) {
  const id = useId();
  return (
    <section className={styles.section} aria-labelledby={id} data-testid="folder">
      <h2 id={id} className={styles.heading}>
        {format("L_EXPORT_FOLDER")}
      </h2>
      <div className={styles.dir}>
        <span id={`${id}-path`} className={styles.path} data-testid="folderPath">
          {folder.path}
        </span>
        <button type="button" className={styles.btn} disabled={disabled} aria-describedby={`${id}-path`} onClick={onPick} data-testid="pickFolder">
          {format("L_EXPORT_FOLDER_CHANGE")}
        </button>
      </div>
      {folder.reverted && (
        <p className={styles.warn} data-testid="folderReverted">
          <Icon name="info" />
          {format("I_EXPORT_FOLDER_RESET")}
        </p>
      )}
      {error && (
        <p className={styles.err} role="alert" data-testid="folderErr">
          {formatError(error)}
        </p>
      )}
    </section>
  );
}

/** 출력 화면(F9). 프로젝트가 바뀌면 처음부터 다시(늦은 응답·입력값을 이어 받지 않음). */
export function ExportScreen({ projectId = "", ...rest }: ScreenProps) {
  return <ExportBody key={projectId} projectId={projectId} {...rest} />;
}

function ExportBody(props: ScreenProps & { projectId: string }) {
  const { title, projectId, navigate } = props;
  const x = useExport(projectId);
  const p = usePrint(projectId);
  if (x.prep === null) return <NoProject {...props} />;
  const bar = (
    <div className={styles.bar}>
      <h1>{x.prep?.name ?? title}</h1>
      <button type="button" className={styles.btn} onClick={() => navigate("editor")} data-testid="back">
        <Icon name="editor" />
        {format("L_EXPORT_BACK")}
      </button>
    </div>
  );
  if (!x.prep)
    return (
      <div className={styles.screen} aria-busy={!x.loadError}>
        {bar}
        {x.loadError && (
          <p className={`${styles.err} ${styles.loadErr}`} role="alert" data-testid="loadErr">
            {formatError(x.loadError)}
          </p>
        )}
      </div>
    );
  const { prep, draft, failed } = x;
  return (
    <div className={styles.screen} data-testid="export">
      {bar}
      <Preview projectId={projectId} label={prep.name} onFallback={x.setFallback} />
      <div className={styles.set}>
        <FormatPicker value={draft.formats} minDpi={x.minDpi} onChange={x.setFormats} />
        <section className={styles.section}>
          <OutputFields dpi={draft.dpi} jpgQuality={draft.jpgQuality} jpgOn={x.jpgOn} onChange={x.setField} />
        </section>
        <PrintPanel p={p} />
        {x.folder && <FolderRow folder={x.folder} error={failed?.at === "pick" ? failed.error : null} disabled={x.busy !== null} onPick={x.pick} />}
        {x.done && <FileList done={x.done} disabled={x.busy !== null} onOpen={x.open} />}
      </div>
      <div className={styles.foot}>
        {failed && failed.at !== "pick" && (
          <p className={styles.err} role="alert" data-testid="runErr">
            {formatError(failed.error)}
          </p>
        )}
        {p.error && (
          <p className={styles.err} role="alert" data-testid="printErr">
            {formatError(p.error)}
          </p>
        )}
        <PrintButton p={p} />
        <button type="button" className={styles.primary} disabled={!x.canRun} onClick={x.request} data-testid="go">
          {format(x.busy === "run" ? "L_EXPORT_RUNNING" : "L_EXPORT_RUN")}
        </button>
      </div>
      {x.confirming && <WarnConfirm warnings={x.warnings} onConfirm={x.go} onCancel={x.cancel} />}
    </div>
  );
}
