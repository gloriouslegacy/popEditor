import { useId } from "react";
import type { OutputFormat } from "../../domain";
import type { ExportDone } from "../../ipc";
import { formatCount } from "../../ui/format";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { FORMATS } from "./exportRules";
import styles from "./Export.module.css";
import panel from "./ExportPanel.module.css";

const KB = 1024;

/** 파일 크기(생성 화면 첨부 목록과 같은 표기). */
const formatBytes = (n: number): string =>
  n >= KB * KB ? format("L_SIZE_MB", { n: (n / KB / KB).toFixed(1) }) : format("L_SIZE_KB", { n: formatCount(Math.max(1, Math.round(n / KB))) });

const formatLabel = (f: OutputFormat) => format(FORMATS.find(([x]) => x === f)![1]);

type Props = {
  done: ExportDone;
  /** 다른 동작 중이면 `폴더 열기`·`폴더 바꾸기` 를 끈다. */
  disabled: boolean;
  onOpen: () => void;
  onPick: () => void;
};

/**
 * 내보내기 결과(F9 #files, 주 버튼 바로 위): 실패가 있으면 저장 실패 상자(제목·형식별 경로 또는 오류,
 * E_SAVE 면 안내·다음 행동·`폴더 바꾸기`), 없으면 `저장한 파일 n개`. 실패가 있어도 이미 쓴 파일은 `만든 파일 n개` 로 보인다.
 */
export function FileList({ done: { files, failures, warnings }, disabled, onOpen, onPick }: Props) {
  const id = useId();
  const saveFail = failures.some((f) => f.error.code === "E_SAVE");
  return (
    <section className={panel.result} aria-labelledby={id} data-testid="files">
      {failures.length > 0 ? (
        <div className={panel.result} role="alert" data-testid="failures">
          <p id={id} className={`${panel.rhead} ${panel.bad}`}>
            <Icon name="warning" />
            {format("L_EXPORT_SAVE_FAIL")}
          </p>
          <ul className={panel.failPaths}>
            {failures.map(({ format: f, error }) => (
              <li key={f}>
                <b>{formatLabel(f)}</b> {error.code === "E_SAVE" ? error.params?.path : formatError(error)}
              </li>
            ))}
          </ul>
          {saveFail && <p>{format("I_EXPORT_SAVE_FAIL_HINT")}</p>}
          {saveFail && <p>{format("I_EXPORT_SAVE_FAIL_NEXT")}</p>}
        </div>
      ) : (
        <p id={id} className={`${panel.rhead} ${panel.ok}`} role="status">
          <Icon name="check" />
          {format("L_EXPORT_FILES", { n: files.length })}
        </p>
      )}
      {failures.length > 0 && files.length > 0 && <p className={styles.hint}>{format("L_EXPORT_MADE", { n: files.length })}</p>}
      {files.length > 0 && (
        <ul className={panel.files} data-testid="savedFiles">
          {files.map((f) => (
            <li key={f.name}>
              <span>{f.name}</span>
              <small>{formatBytes(f.bytes)}</small>
            </li>
          ))}
        </ul>
      )}
      {warnings.length > 0 && (
        <ul className={panel.notes} data-testid="outWarnings">
          {warnings.map((w, i) => (
            <li key={i} className={styles.warn}>
              <Icon name="warning" />
              {format(w.code, w.params)}
            </li>
          ))}
        </ul>
      )}
      {(files.length > 0 || saveFail) && (
        <div className={panel.acts}>
          {files.length > 0 && (
            <button type="button" className={styles.btn} disabled={disabled} onClick={onOpen} data-testid="openDir">
              <Icon name="projects" />
              {format("L_EXPORT_OPEN_FOLDER")}
            </button>
          )}
          {saveFail && (
            <button type="button" className={styles.btn} disabled={disabled} onClick={onPick} data-testid="failFolder">
              {format("L_EXPORT_FOLDER_CHANGE")}
            </button>
          )}
        </div>
      )}
    </section>
  );
}
