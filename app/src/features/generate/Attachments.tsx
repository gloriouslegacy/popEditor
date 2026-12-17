import { useRef, useState, type ReactNode } from "react";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { AttachList } from "./AttachList";
import styles from "./Attachments.module.css";
import panel from "./GeneratePanel.module.css";
import type { Ask, Attachment, useAttachments } from "./useAttachments";

export { attachmentKeys, type Attachment } from "./useAttachments";

type Att = ReturnType<typeof useAttachments>;

const ACCEPT = ".png,.jpg,.jpeg,.svg,.pdf,.ai";

/** 손상 파일 확인: 그 파일을 빼고 남은 파일을 계속 가져올지. */
const BrokenAsk = ({ ask }: { ask: Ask }) => (
  <div className={styles.ask} data-testid="brokenAsk">
    <p>
      {ask.text}
      <br />
      {format("I_ATTACH_SKIP")}
    </p>
    <div className={styles.askBar}>
      <button type="button" className={styles.btn} autoFocus onClick={() => ask.answer(true)}>
        {format("L_ATTACH_SKIP")}
      </button>
      <button type="button" className={styles.btn} onClick={() => ask.answer(false)}>
        {format("L_CANCEL")}
      </button>
    </div>
  </div>
);

/** 입력 카드 왼쪽 `+` 메뉴(F5·F21): 파일에서 추가(숨긴 파일 칸)·클립보드에서 붙여넣기. 가져오는 중·잠금이면 열리지 않는다. */
export function AttachMenu({ att }: { att: Att }) {
  const m = att.menu;
  const input = useRef<HTMLInputElement>(null);
  const items = ["L_AIP_ATTACH_FILE", "L_ATTACH_PASTE"] as const;
  const choose = (key: (typeof items)[number]) => m.pick(() => (key === "L_AIP_ATTACH_FILE" ? input.current?.click() : att.paste()))();
  const label = format("L_AIP_ATTACH");
  return (
    <div {...m.wrapProps} className={`${m.wrapProps.className} ${panel.plus}`}>
      <button {...m.buttonProps} className={panel.plusBtn} aria-label={label} title={label}>
        <Icon name="plus" />
      </button>
      {m.open && (
        <ul {...m.menuProps} aria-label={label}>
          {items.map((key) => (
            <li key={key} role="none">
              <button type="button" role="menuitem" onClick={() => choose(key)}>
                {format(key)}
              </button>
            </li>
          ))}
        </ul>
      )}
      <input
        ref={input}
        type="file"
        multiple
        accept={ACCEPT}
        hidden
        data-testid="fileInput"
        onChange={(e) => {
          const picked = [...(e.target.files ?? [])];
          e.target.value = "";
          att.add(picked);
        }}
      />
    </div>
  );
}

/** 입력 카드 위 `첨부 사진` 줄(있을 때만)과 진행·거부 안내. 형식·크기·개수 거부는 그 파일만. */
export function AttachStatus({ att, files }: { att: Att; files: Attachment[] }) {
  const { root, loading, ask, errors, busy, remove } = att;
  return (
    <div ref={root} className={panel.attach} data-testid="attachments">
      {files.length > 0 && (
        <div className={panel.row}>
          <span className={panel.label} id="gen-attach-label">
            {format("L_GEN_ATTACH_PHOTOS")}
          </span>
          <AttachList files={files} busy={busy} onRemove={remove} />
        </div>
      )}
      {/* 읽어 주는 영역은 늘 두고 내용만 넣는다(새로 그린 영역은 화면 읽기 프로그램이 놓친다). */}
      <p className={styles.hint} role="status">
        {loading && format("I_ATTACH_LOADING", { file: loading })}
      </p>
      <div role="alert">
        {ask && <BrokenAsk ask={ask} />}
        {errors.length > 0 && (
          <p className={styles.err} data-testid="fileErr">
            {errors.join("\n")}
          </p>
        )}
      </div>
    </div>
  );
}

/** 끌어 놓기 받는 곳 = 시안 생성 AI 패널 전체(ui.md). 가져오는 중·잠금이면 표시하지 않고 놓아도 받지 않는다. */
export function DropZone({ att, children }: { att: Att; children: ReactNode }) {
  const [over, setOver] = useState(false);
  return (
    <div
      className={`${panel.drop} ${over ? panel.over : ""}`}
      data-testid="aiDrop"
      onDragOver={(e) => {
        e.preventDefault();
        setOver(!att.off);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        att.add([...e.dataTransfer.files]);
      }}
    >
      {children}
    </div>
  );
}
