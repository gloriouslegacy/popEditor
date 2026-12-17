import { useEffect, useId, useState } from "react";
import { DesignView, useFontDeps, useLayouts, type FontSource, type LayoutDeps } from "../../canvas";
import type { Design, Grid } from "../../domain";
import { AppError, asAppError, assetUrl, fonts, log, projects, type ExportFolder, type ExportPrep, type Opened } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import { NoProject } from "../../ui/NoProject";
import { fieldError, isVector, mmSize, tileSize, type ExportDraft } from "./exportRules";
import { FileList } from "./FileList";
import { FormatPicker } from "./FormatPicker";
import { OutputFields } from "./OutputFields";
import { PrintPanel } from "./PrintPanel";
import { useExport } from "./useExport";
import { usePrint } from "./usePrint";
import { WarnConfirm } from "./WarnConfirm";
import styles from "./Export.module.css";
import panel from "./ExportPanel.module.css";

/** 미리보기 폰트 의존. 목록 실패 중 AppError 가 아닌 값(버그)만 E_IPC 로 한 줄(D6-1). */
const fontSource: FontSource = {
  list: () => fonts.list().catch((e) => Promise.reject(asAppError(e, "fonts_list", "export"))),
  layout: fonts.layout,
  assetUrl,
};

/** 미리보기가 대체 폰트 여부를 알게 되면 부른다(확인창 경고). 시안을 못 열면 false — 판정할 글자가 없다. */
type OnFallback = (fallback: boolean) => void;

/** projects.open 결과(시안·프로젝트 프리셋). 여는 중·실패·없음은 null, 화면을 떠난 뒤 온 응답은 버린다. */
function useOpened(projectId: string, onFallback: OnFallback): Opened | null {
  const [opened, setOpened] = useState<Opened | null>(null);
  useEffect(() => {
    let live = true;
    projects.open(projectId).then(
      (got) => {
        if (!live) return;
        if (got) setOpened(got);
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
  return opened;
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

/** 칸 경계 선(화면에만, 저장 파일과 무관). 미리보기와 같은 viewBox 라 그림 위에 겹친다. */
function SplitLines({ w, h, grid }: { w: number; h: number; grid: Grid }) {
  const tile = tileSize(w, h, grid);
  const at = (n: number, step: number) => Array.from({ length: n - 1 }, (_, i) => (i + 1) * step);
  return (
    <svg className={styles.lines} viewBox={`0 0 ${w} ${h}`} aria-hidden="true" data-testid="splitLines">
      {at(grid.cols, tile.w).map((x) => (
        <line key={`x${x}`} x1={x} x2={x} y1={0} y2={h} />
      ))}
      {at(grid.rows, tile.h).map((y) => (
        <line key={`y${y}`} x1={0} x2={w} y1={y} y2={y} />
      ))}
    </svg>
  );
}

/** `품질` 묶음의 PDF 페이지 크기: PDF·.ai 를 골랐고 DPI 가 범위 안일 때만, 이번 DPI 기준. */
function pdfPage(prep: ExportPrep, draft: ExportDraft) {
  const on = draft.formats.some(isVector) && fieldError("dpi", draft.dpi) === null;
  return on ? mmSize(prep.w, prep.h, Number(draft.dpi)) : null;
}

type PreviewProps = { projectId: string; label: string; design: Design | null; onFallback: OnFallback; lines: Grid | null };

/** 시안 미리보기(편집기와 같은 canvas 그리기). 여는 중·실패면 빈 칸. */
function Preview({ projectId, label, design, onFallback, lines }: PreviewProps) {
  const deps = useFontDeps(fontSource);
  return (
    <div className={styles.stage} data-testid="preview">
      <div className={styles.view}>
        {design && deps && <Drawn projectId={projectId} label={label} design={design} deps={deps} onFallback={onFallback} />}
        {design && lines && <SplitLines w={design.canvas.w} h={design.canvas.h} grid={lines} />}
      </div>
    </div>
  );
}

type FolderProps = { folder: ExportFolder; error: AppError | null; disabled: boolean; onPick: () => void };

/** `저장` 묶음: 폴더 경로, 마지막 폴더가 사라져 기본 폴더로 되돌렸으면 안내, 폴더 고르기 실패는 이 줄 아래. */
function FolderRow({ folder, error, disabled, onPick }: FolderProps) {
  const id = useId();
  return (
    <section className={panel.section} aria-labelledby={id} data-testid="folder">
      <h2 id={id} className={panel.heading}>
        {format("L_SAVE")}
      </h2>
      <div className={panel.field}>
        <span id={`${id}-label`}>{format("L_EXPORT_FOLDER")}</span>
        <div className={panel.dir}>
          <Icon name="projects" />
          <span id={`${id}-path`} className={panel.path} data-testid="folderPath">
            {folder.path}
          </span>
          <button
            type="button"
            className={styles.btn}
            disabled={disabled}
            aria-describedby={`${id}-label ${id}-path`}
            onClick={onPick}
            data-testid="pickFolder"
          >
            {format("L_EXPORT_FOLDER_CHANGE")}
          </button>
        </div>
      </div>
      <p className={styles.hint}>{format("I_EXPORT_NAME_BUMP")}</p>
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

type SplitProps = { grid: Grid; tile: { w: number; h: number }; lines: boolean; onLines: (on: boolean) => void };

/** `비디오월 분할` 묶음: 프로젝트 프리셋의 열×행·한 칸 px. 1×1 이 아니면 칸마다 한 장씩 더 저장된다는 안내(F9)와 분할 선 보기. */
function SplitGroup({ grid, tile, lines, onLines }: SplitProps) {
  const id = useId();
  const split = grid.cols * grid.rows > 1;
  return (
    <section className={panel.section} aria-labelledby={id} data-testid="split">
      <h2 id={id} className={panel.heading}>
        {format("L_PRESET_GROUP_SPLIT")}
      </h2>
      <p className={panel.kv}>
        <span>{format("L_EXPORT_GRID", { cols: grid.cols, rows: grid.rows })}</span>
        <span>{format("L_EXPORT_TILE", tile)}</span>
      </p>
      {split && <p className={styles.hint}>{format("I_EXPORT_TILES")}</p>}
      {split && (
        <label className={styles.check}>
          <input type="checkbox" checked={lines} onChange={(e) => onLines(e.target.checked)} data-testid="showLines" />
          {format("L_EXPORT_SPLIT_LINES")}
        </label>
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
  const opened = useOpened(projectId, x.setFallback);
  const [lines, setLines] = useState(true);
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
  const grid = opened?.meta.preset.grid;
  const showLines = grid && lines && grid.cols * grid.rows > 1 ? grid : null;
  return (
    <div className={styles.screen} data-testid="export">
      {bar}
      <Preview
        projectId={projectId}
        label={prep.name}
        design={opened?.design ?? null}
        onFallback={x.setFallback}
        lines={showLines}
      />
      <div className={styles.set}>
        <FormatPicker value={draft.formats} minDpi={x.minDpi} onChange={x.setFormats} />
        {x.folder && <FolderRow folder={x.folder} error={failed?.at === "pick" ? failed.error : null} disabled={x.busy !== null} onPick={x.pick} />}
        <OutputFields dpi={draft.dpi} jpgQuality={draft.jpgQuality} jpgOn={x.jpgOn} pdfMm={pdfPage(prep, draft)} onChange={x.setField} />
        {grid && <SplitGroup grid={grid} tile={tileSize(prep.w, prep.h, grid)} lines={lines} onLines={setLines} />}
        <PrintPanel p={p} realMm={mmSize(prep.w, prep.h, prep.dpi)} />
      </div>
      <div className={styles.foot}>
        {x.done && <FileList done={x.done} disabled={x.busy !== null} onOpen={x.open} onPick={x.pick} />}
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
        <button type="button" className={styles.primary} disabled={!x.canRun} onClick={x.request} data-testid="go">
          {format(x.busy === "run" ? "L_EXPORT_RUNNING" : "L_EXPORT_RUN")}
        </button>
      </div>
      {x.confirming && <WarnConfirm warnings={x.warnings} onConfirm={x.go} onCancel={x.cancel} />}
    </div>
  );
}
