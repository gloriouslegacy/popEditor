import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { settings } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { refreshModels, useAiOverview } from "../aiStore";
import { autoTarget, defaultPick } from "./connChoice";
import { ConnPopover, type ConnValue } from "./ConnPopover";
import { modelShort, shortName } from "../connText";
import styles from "./Chip.module.css";

type Props = {
  /** 이번 요청에 고른 값(부른 쪽이 가짐). null = 고를 연결 없음(E_NO_PROVIDER). */
  value: ConnValue | null;
  /** 고르거나, 값이 없어 기본값을 계산했거나, 고른 모델·강도가 그 연결 목록에서 사라지면 부른다. */
  onChange: (v: ConnValue | null) => void;
  /** 마지막 사용 연결 id(기본값 계산용, T7.9). */
  lastProvider: string | null;
  /** `모델 관리…` — 설정 창 AI 절을 연다. */
  onManage: () => void;
  /** 작업 중(T7.12). */
  disabled?: boolean;
  /** true 면 팝업을 칩 대신 부른 쪽의 가장 가까운 위치 기준 조상(position 이 있는 상자) 폭에 맞춘다. 기본은 칩 왼쪽 기준 320px. */
  popoverFill?: boolean;
};

function chipLabel(ov: settings.AiOverview, value: ConnValue | null): string {
  const auto = autoTarget(ov);
  if (value?.pick === "auto" && auto) return format("L_CONN_CHIP", { name: format("L_GEN_PROVIDER_AUTO"), detail: modelShort(auto) });
  const conn = ov.conns.find((c) => c.id === value?.pick);
  return conn && value ? format("L_CONN_CHIP", { name: shortName(conn), detail: modelShort(conn, value.model) }) : format("E_NO_PROVIDER");
}

/**
 * 개요에 맞춘 값: 값이 없을 때만 기본값으로. 고른 연결은 못 쓰게 돼도 바꾸지 않고(F5 자동 전환 없음, 막기는 부른 쪽 providerError),
 * 모델·강도가 그 연결 목록에 없으면 null(기본)로. 그대로면 같은 객체.
 */
function fitValue(ov: settings.AiOverview, value: ConnValue | null, last: string | null): ConnValue | null {
  if (!value) {
    const d = defaultPick(ov, last);
    return d === "E_NO_PROVIDER" ? null : { pick: d, model: null, effort: null };
  }
  const c = ov.conns.find((x) => x.id === value.pick)?.choice;
  const model = value.model && c?.models.includes(value.model) ? value.model : null;
  const effort = value.effort && c?.efforts.includes(value.effort) ? value.effort : null;
  return model === value.model && effort === value.effort ? value : { ...value, model, effort };
}

/** 생성·편집기의 연결 칩(F12): `<연결 또는 자동> · <모델>` 을 보이고, 누르면 위로 ConnPopover. Esc·바깥 클릭으로 닫는다. */
export function ConnChip({ value, onChange, lastProvider, onManage, disabled = false, popoverFill = false }: Props) {
  const { overview: ov } = useAiOverview();
  const [open, setOpen] = useState(false);
  const [maxHeight, setMaxHeight] = useState(0);
  const wrap = useRef<HTMLDivElement>(null);
  const chip = useRef<HTMLButtonElement>(null);
  const popId = useId();
  const checking = !ov || ov.connBadge.state === "checking";
  if (open && (disabled || checking)) setOpen(false);

  // 확인 중엔 기본값이 E_NO_PROVIDER 로 나오므로 확인이 끝난 개요로만 다시 계산한다.
  useEffect(() => {
    if (!ov || ov.connBadge.state === "checking") return;
    const next = fitValue(ov, value, lastProvider);
    if (next !== value) onChange(next);
  }, [ov, value, lastProvider, onChange]);

  // 포커스가 팝업 안이거나 갈 곳이 없을 때만 칩으로 돌린다(바깥 입력칸을 눌렀으면 그대로).
  const close = useCallback(() => {
    const at = document.activeElement;
    setOpen(false);
    if (!at || at === document.body || wrap.current?.contains(at)) chip.current?.focus();
  }, []);

  useEffect(() => {
    if (!open) return;
    const onDoc = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) close();
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open, close]);

  const fill = popoverFill ? ` ${styles.fill}` : "";
  const label = !ov || checking ? format("L_SUB_CHECKING") : chipLabel(ov, value);
  const toggle = () => {
    if (open) return close();
    setMaxHeight((chip.current?.getBoundingClientRect().top ?? 0) - 12);
    setOpen(true);
    void refreshModels();
  };

  return (
    <div ref={wrap} className={styles.wrap + fill}>
      <button
        ref={chip}
        type="button"
        data-testid="connChip"
        className={styles.chip}
        disabled={disabled || checking}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? popId : undefined}
        aria-label={`${format("L_CONN_POP")}: ${label}`}
        onClick={toggle}
      >
        <Icon name="generate" />
        <span className={styles.text}>{label}</span>
        <Icon name="up" />
      </button>
      {open && ov && (
        <div className={styles.anchor + fill} style={{ maxHeight }}>
          <ConnPopover
            id={popId}
            ov={ov}
            value={value}
            onChange={onChange}
            onClose={close}
            onManage={() => {
              close();
              onManage();
            }}
          />
        </div>
      )}
    </div>
  );
}
