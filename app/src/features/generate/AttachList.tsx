import { Icon } from "../../ui/Icon";
import { formatCount } from "../../ui/format";
import { format } from "../../ui/messages";
import panel from "./GeneratePanel.module.css";
import type { Attachment } from "./useAttachments";

const REF = /\.(pdf|ai)$/i;
const KB = 1024;

const sizeText = (n: number): string =>
  n >= KB * KB ? format("L_SIZE_MB", { n: (n / KB / KB).toFixed(1) }) : format("L_SIZE_KB", { n: formatCount(Math.max(1, Math.round(n / KB))) });

const FileRow = ({ file, busy, onRemove }: { file: Attachment; busy: boolean; onRemove: () => void }) => (
  <li className={file.key === null ? `${panel.file} ${panel.wide}` : panel.file}>
    <span className={panel.name} title={file.name}>
      {file.name}
    </span>
    {REF.test(file.name) && <small>{format("L_ATTACH_REF")}</small>}
    {file.size !== null && <small className={panel.size}>{sizeText(file.size)}</small>}
    <button type="button" className={panel.x} aria-label={format("L_ATTACH_REMOVE", { name: file.name })} disabled={busy} onClick={onRemove}>
      <Icon name="close" />
    </button>
    {file.key === null && <small className={panel.note}>{format("I_ATTACH_REF_ONLY")}</small>}
  </li>
);

/** 첨부 사진 작은 목록(이름·참고만·크기·빼기). 라벨은 부른 쪽 `gen-attach-label`. */
export function AttachList({ files, busy, onRemove }: { files: Attachment[]; busy: boolean; onRemove: (i: number) => void }) {
  return (
    <ul className={panel.files} aria-labelledby="gen-attach-label">
      {files.map((f, i) => (
        <FileRow key={`${f.key ?? f.name}-${i}`} file={f} busy={busy} onRemove={() => onRemove(i)} />
      ))}
    </ul>
  );
}
