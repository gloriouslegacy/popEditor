import { useEffect, useId, useRef, type KeyboardEvent, type ReactNode } from "react";
import type { settings } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { autoTarget, usableGroups, type ConnPick } from "./connChoice";
import { connName } from "./KeyCard";
import styles from "./Chip.module.css";

/** 이번 요청에 쓸 연결·모델·강도. model·effort null = 그 연결의 설정값(`기본`), 자동이면 늘 null. */
export type ConnValue = { pick: ConnPick; model: string | null; effort: settings.Effort | null };

type Conn = settings.ConnRow;

/** 칩 이름(F12): 키 연결은 `<회사> 키`, 나머지는 설정 카드 이름. */
export const shortName = (c: Conn) => format(`L_CONN_${c.id.toUpperCase()}${c.group === "key" ? "_SHORT" : ""}`);

// shortcut: 모델 짧은 이름표(Opus 등)가 백엔드 catalog 에만 있어 모델 ID 를 그대로 보인다, 개요 choice 에 이름표 칸이 생기면 바꾼다.
/** 설정값 모델 표시: CLI 는 null = `CLI 기본값`, HTTP 는 null = 첫 모델(백엔드 규칙). */
export const setModel = (c: Conn) =>
  c.choice.model ?? (c.transport === "cli" ? format("L_AI_MODEL_DEFAULT") : (c.choice.models[0] ?? ""));

const NOTE: Partial<Record<Conn["group"], string>> = { key: "L_CONN_NOTE_KEY", free: "L_CONN_NOTE_FREE" };

type RowProps = { on: boolean; onPick: () => void; children: ReactNode };

const Row = ({ on, onPick, children }: RowProps) => (
  <button type="button" data-row="" className={styles.row} aria-pressed={on} onClick={onPick}>
    <span>{children}</span>
  </button>
);

function ConnBlock({ conn, value, onChange }: { conn: Conn; value: ConnValue | null; onChange: (v: ConnValue) => void }) {
  const head = useId();
  const mine = value?.pick === conn.id;
  const pick = (model: string | null) => onChange({ pick: conn.id, model, effort: mine ? value.effort : null });
  return (
    <div role="group" aria-labelledby={head}>
      <h3 id={head} className={styles.head}>
        {connName(conn.id)}
        <span className={styles.tag}>{format(`L_CONN_TAG_${conn.group.toUpperCase()}`)}</span>
      </h3>
      <Row on={mine && value.model === null} onPick={() => pick(null)}>
        {format("L_CONN_POP_DEFAULT", { model: setModel(conn) })}
      </Row>
      {conn.choice.models.map((m) => (
        <Row key={m} on={mine && value.model === m} onPick={() => pick(m)}>
          <b>{m}</b>
        </Row>
      ))}
    </div>
  );
}

function EffortRow({ conn, value, onChange }: { conn: Conn | null; value: ConnValue; onChange: (v: ConnValue) => void }) {
  const head = useId();
  const levels: (settings.Effort | null)[] = [null, ...(conn?.choice.efforts ?? [])];
  return (
    <>
      <h3 id={head} className={styles.head}>
        {format("L_AI_EFFORT")}
      </h3>
      <div role="group" aria-labelledby={head} className={styles.efforts}>
        {levels.map((e) => (
          <button key={e ?? "default"} type="button" aria-pressed={value.effort === e} onClick={() => onChange({ ...value, effort: e })}>
            {format(e ? `L_AI_EFFORT_${e.toUpperCase()}` : "L_CONN_EFFORT_DEFAULT")}
          </button>
        ))}
      </div>
    </>
  );
}

type Props = {
  ov: settings.AiOverview;
  /** null = 고를 연결 없음(E_NO_PROVIDER). */
  value: ConnValue | null;
  onChange: (v: ConnValue) => void;
  /** `모델 관리…` — 부른 쪽이 설정 창 AI 절을 연다. */
  onManage: () => void;
  /** Esc. */
  onClose: () => void;
  id?: string;
};

/** 연결·모델·추론 강도 팝업(F12, T12.12): 자동 줄 → 쓸 수 있는 연결 묶음 → 강도 → `모델 관리…` → 안내. 위·아래 화살표로 줄 이동. */
export function ConnPopover({ ov, value, onChange, onManage, onClose, id }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const box = ref.current;
    (box?.querySelector<HTMLElement>("[data-row][aria-pressed=true]") ?? box?.querySelector<HTMLElement>("[data-row]"))?.focus();
  }, []);
  const auto = autoTarget(ov);
  const conn = ov.conns.find((c) => c.id === value?.pick) ?? null;
  const note = conn && NOTE[conn.group];

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      onClose();
      return;
    }
    const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!d || !ref.current) return;
    const rows = [...ref.current.querySelectorAll<HTMLElement>("[data-row]")];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    rows[(at + d + rows.length) % rows.length].focus();
  };

  return (
    <div ref={ref} id={id} role="dialog" aria-label={format("L_CONN_POP")} className={styles.pop} onKeyDown={onKeyDown}>
      {auto && (
        <Row on={value?.pick === "auto"} onPick={() => onChange({ pick: "auto", model: null, effort: null })}>
          {format("L_CONN_POP_AUTO", { name: shortName(auto), model: setModel(auto) })}
        </Row>
      )}
      {usableGroups(ov).flatMap((g) => g.conns.map((c) => <ConnBlock key={c.id} conn={c} value={value} onChange={onChange} />))}
      {value && <EffortRow conn={conn} value={value} onChange={onChange} />}
      <hr className={styles.rule} />
      <button type="button" data-row="" className={styles.row} onClick={onManage}>
        <Icon name="settings" />
        {format("L_CONN_MANAGE")}
      </button>
      <p className={styles.note}>
        {note && <span>{format(note)}</span>}
        <span>{format("L_CONN_NOTE_ONCE")}</span>
      </p>
    </div>
  );
}
