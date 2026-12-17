import { useCallback, useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import type { settings } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { refreshModels, useAiOverview } from "../aiStore";
import { effortKey, fullName, modelShort, statusKey } from "../connText";
import { effortsFor, fitEffort } from "../modelRules";
import { fitValue, shownModel, type ConnValue, type PickPlace } from "./connChoice";
import { ConnMenu } from "./ConnMenu";
import { ModelMenu } from "./ModelMenu";
import styles from "./AiPick.module.css";

type Which = "conn" | "model";

type Props = {
  /** 이번 요청에 고른 값(부른 쪽이 가짐). null = 기본 AI 없음(F22 — 실행 끔·안내는 부른 쪽). */
  value: ConnValue | null;
  /** 고르거나, 값이 없어 처음 값을 계산했거나, 고른 모델·강도가 그 연결 목록에서 사라지면 부른다. */
  onChange: (v: ConnValue | null) => void;
  /** 처음 값 규칙(F22): 생성 = 기본 AI, 편집기 = 마지막 연결이 쓸 수 있으면 그것 → 기본 AI. */
  place: PickPlace;
  /** 그 프로젝트에서 마지막에 쓴 연결(편집기만 봄). */
  lastProvider: settings.ConnId | null;
  /** `모델 관리…` — 설정 창 AI 절을 연다. */
  onManage: () => void;
  disabled?: boolean;
};

type BtnProps = {
  ref: RefObject<HTMLButtonElement | null>;
  /** 단추 이름(`연결`·`모델·추론 강도`) — 접근성 이름은 `<이름>: <보이는 글자>`. */
  name: string;
  text: string;
  open: boolean;
  menuId: string;
  off: boolean;
  onClick: () => void;
  children: ReactNode;
};

function PickButton({ ref, name, text, open, menuId, off, onClick, children }: BtnProps) {
  return (
    <button
      ref={ref}
      type="button"
      className={styles.btn}
      disabled={off}
      aria-haspopup="menu"
      aria-expanded={open}
      aria-controls={open ? menuId : undefined}
      aria-label={`${name}: ${text}`}
      onClick={onClick}
    >
      {children}
      <Icon name="down" />
    </button>
  );
}

/** 입력 카드 밖 아래 줄(F21): 왼쪽 `<연결> ▾`(ConnMenu), 오른쪽 `<모델> <강도> ▾`(ModelMenu, 연결이 정해졌을 때만). 메뉴는 위로 연다. */
export function AiPick({ value, onChange, place, lastProvider, onManage, disabled = false }: Props) {
  const { overview: ov } = useAiOverview();
  const [open, setOpen] = useState<Which | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const connBtn = useRef<HTMLButtonElement>(null);
  const modelBtn = useRef<HTMLButtonElement>(null);
  const menuId = useId();
  const checking = !ov || ov.connBadge.state === "checking";
  if (open && (disabled || checking)) setOpen(null);

  // 확인 중엔 처음 값이 NO_DEFAULT 로 나오므로 확인이 끝난 개요로만 다시 계산한다.
  useEffect(() => {
    if (!ov || ov.connBadge.state === "checking") return;
    const next = fitValue(ov, value, place, lastProvider);
    if (next !== value) onChange(next);
  }, [ov, value, place, lastProvider, onChange]);

  // 포커스가 메뉴 안이거나 갈 곳이 없을 때만 단추로 돌린다(바깥 입력칸을 눌렀으면 그대로).
  const close = useCallback(() => {
    const at = document.activeElement;
    if (!at || at === document.body || wrap.current?.contains(at)) (open === "model" ? modelBtn : connBtn).current?.focus();
    setOpen(null);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) close();
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open, close]);

  const toggle = (w: Which) => {
    if (open === w) return close();
    setOpen(w);
    void refreshModels();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (open && e.key === "Tab") close();
  };

  const conn = ov?.conns.find((c) => c.id === value?.pick) ?? null;
  const connText = checking ? format("L_SUB_CHECKING") : conn ? fullName(conn.id) : format("L_AI_NO_DEFAULT");
  const connState = conn && !conn.direct ? format(statusKey(conn)) : null;
  const model = conn && value ? shownModel(conn.choice, value.model) : null;
  const effort = conn && value ? (value.effort ?? fitEffort(effortsFor(conn.choice, model), conn.choice.effort)) : null;
  const modelText = conn ? modelShort(conn, model) : "";
  const effortText = effort ? format(effortKey(effort)) : null;
  const off = disabled || checking;
  const pickConn = (id: settings.ConnId) => {
    if (id !== value?.pick) onChange({ pick: id, model: null, effort: null });
  };

  return (
    <div ref={wrap} className={styles.row} onKeyDown={onKeyDown}>
      <PickButton ref={connBtn} name={format("L_AIP_CONN")} text={[connText, connState].filter(Boolean).join(" ")} open={open === "conn"} menuId={menuId} off={off} onClick={() => toggle("conn")}>
        <span className={styles.text}>{connText}</span>
        {connState && <span className={styles.val}>{connState}</span>}
      </PickButton>
      {conn && value && (
        <PickButton ref={modelBtn} name={format("L_AIP_MODEL")} text={[modelText, effortText].filter(Boolean).join(" ")} open={open === "model"} menuId={menuId} off={off} onClick={() => toggle("model")}>
          <span className={styles.text}>{modelText}</span>
          {effortText && <span className={styles.val}>{effortText}</span>}
        </PickButton>
      )}
      {open === "conn" && ov && <ConnMenu id={menuId} ov={ov} value={conn?.id ?? null} onPick={pickConn} onManage={onManage} onClose={close} />}
      {open === "model" && conn && value && (
        <ModelMenu id={menuId} choice={conn.choice} value={value} onPick={(v) => onChange({ ...value, ...v })} onClose={close} />
      )}
    </div>
  );
}
