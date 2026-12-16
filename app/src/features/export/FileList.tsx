import { useId } from "react";
import type { OutputFormat } from "../../domain";
import type { ExportDone } from "../../ipc";
import { formatCount } from "../../ui/format";
import { Icon } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { FORMATS } from "./exportRules";
import styles from "./Export.module.css";

const KB = 1024;

/** 파일 크기(생성 화면 첨부 목록과 같은 표기). */
const formatBytes = (n: number): string =>
  n >= KB * KB ? format("L_SIZE_MB", { n: (n / KB / KB).toFixed(1) }) : format("L_SIZE_KB", { n: formatCount(Math.max(1, Math.round(n / KB))) });

const formatLabel = (f: OutputFormat) => format(FORMATS.find(([x]) => x === f)![1]);

type Props = {
  done: ExportDone;
  /** 다른 동작 중이면 `폴더 열기` 를 끈다. */
  disabled: boolean;
  onOpen: () => void;
};

/** 내보내기 결과(F9 #files): 저장한 파일 이름·크기, 실패한 형식과 오류, 출력 경고, `폴더 열기`. 실패가 있어도 이미 쓴 파일은 보인다. */
export function FileList({ done: { files, failures, warnings }, disabled, onOpen }: Props) {
  const id = useId();
  return (
    <section className={styles.section} aria-labelledby={id} data-testid="files">
      <h2 id={id} className={styles.heading}>
        {format("L_EXPORT_FILES")}
      </h2>
      {files.length > 0 && (
        <p className={styles.hint} role="status">
          {format("I_EXPORT_DONE", { n: files.length })}
        </p>
      )}
      {failures.length > 0 && (
        <ul className={styles.notes} role="alert" data-testid="failures">
          {failures.map(({ format: f, error }) => (
            <li key={f} className={styles.err}>
              <Icon name="warning" />
              <span>
                <b>{formatLabel(f)}</b> {formatError(error)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {files.length > 0 && (
        <ul className={styles.files} data-testid="savedFiles">
          {files.map((f) => (
            <li key={f.name}>
              <span>{f.name}</span>
              <small>{formatBytes(f.bytes)}</small>
            </li>
          ))}
        </ul>
      )}
      {warnings.length > 0 && (
        <ul className={styles.notes} data-testid="outWarnings">
          {warnings.map((w, i) => (
            <li key={i} className={styles.warn}>
              <Icon name="warning" />
              {format(w.code, w.params)}
            </li>
          ))}
        </ul>
      )}
      {files.length > 0 && (
        <button type="button" className={styles.btn} disabled={disabled} onClick={onOpen} data-testid="openDir">
          <Icon name="projects" />
          {format("L_EXPORT_OPEN_FOLDER")}
        </button>
      )}
    </section>
  );
}
