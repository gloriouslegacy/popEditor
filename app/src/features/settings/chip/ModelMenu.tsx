import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { settings } from "../../../ipc";
import { Icon } from "../../../ui/Icon";
import { format } from "../../../ui/messages";
import { effortKey } from "../connText";
import { effortsFor, fitEffort } from "../modelRules";
import styles from "./AiPick.module.css";

type Effort = settings.Effort;
type Value = { model: string | null; effort: Effort | null };
type SubKind = "effort" | "more";
type Opt = { key: string; label: string; on: boolean; pick: () => void };

type Props = {
  /** 그 연결의 AiOverview 행 choice. */
  choice: settings.ModelChoice;
  /** 이번 요청 값. null = 그 연결 설정값(강도는 그 모델에 맞춘 값, F18) — 그 줄에 ✓. */
  value: Value;
  /** 모델·강도를 고름(onClose 뒤). 모델을 바꾸면 맞춘 강도와 함께 한 번. */
  onPick: (v: Value) => void;
  /** Esc(하위 메뉴가 닫혀 있을 때)·고름 — 부른 쪽이 메뉴를 닫고 단추로 포커스를 돌린다. */
  onClose: () => void;
  id?: string;
};

/** 앞에 보이는 모델 수 — 넘으면 `더 많은 모델 >` 하위 메뉴(s8 §11-1). */
const FRONT = 4;
const ITEM = "[role^=menuitem]";
/** 그 메뉴 자신의 항목(안에 든 하위 메뉴 항목 빼고). */
const own = (menu: Element) => [...menu.querySelectorAll<HTMLElement>(ITEM)].filter((el) => el.closest("[role=menu]") === menu);

function Opts({ opts }: { opts: Opt[] }) {
  return opts.map((o) => (
    <button key={o.key} type="button" role="menuitemradio" aria-checked={o.on} className={styles.opt} onClick={o.pick}>
      <span className={styles.name}>{o.label}</span>
      <span className={styles.check}>
        <Icon name="check" />
      </span>
    </button>
  ));
}

type SubRowProps = { kind: SubKind; label: string; val?: string; open: boolean; subId: string; onOpen: (k: SubKind) => void };

function SubRow({ kind, label, val, open, subId, onOpen }: SubRowProps) {
  return (
    <button
      type="button"
      role="menuitem"
      aria-haspopup="menu"
      aria-expanded={open}
      aria-controls={open ? subId : undefined}
      data-sub={kind}
      className={styles.opt}
      onClick={() => onOpen(kind)}
    >
      <span className={styles.name}>{label}</span>
      {val && <span className={styles.state}>{val}</span>}
      <Icon name="right" />
    </button>
  );
}

/** 하위 메뉴 하나와 메뉴 키: 열면 ✓ 줄(없으면 첫 줄), ↑↓ 그 메뉴 안에서 돌기, → 하위 열고 첫 항목, ←·Esc 하위 닫고 부모 줄로, 하위가 없으면 Esc = onClose. */
function useSubMenu(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  const subRef = useRef<HTMLDivElement>(null);
  const [sub, setSub] = useState<SubKind | null>(null);
  useEffect(() => {
    const box = ref.current;
    (box?.querySelector<HTMLElement>("[aria-checked=true]") ?? box?.querySelector<HTMLElement>(ITEM))?.focus();
  }, []);
  useEffect(() => {
    if (sub) subRef.current?.querySelector<HTMLElement>(ITEM)?.focus();
  }, [sub]);
  const open = (k: SubKind) => (k === sub ? subRef.current?.querySelector<HTMLElement>(ITEM)?.focus() : setSub(k));
  const back = () => {
    ref.current?.querySelector<HTMLElement>("[aria-expanded=true]")?.focus();
    setSub(null);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const at = document.activeElement as HTMLElement;
    const menu = at.closest("[role=menu]");
    if (e.key === "Escape") {
      e.stopPropagation();
      return sub ? back() : onClose();
    }
    if (e.key === "ArrowLeft" && sub) return back();
    if (e.key === "ArrowRight" && at.dataset.sub) return open(at.dataset.sub as SubKind);
    const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!d || !menu) return;
    e.preventDefault();
    if (menu === ref.current) setSub(null);
    const items = own(menu);
    items[(items.indexOf(at) + d + items.length) % items.length].focus();
  };
  return { ref, subRef, sub, open, onKeyDown };
}

/** 모델 메뉴(F21 T21.10·F18 T18.5): `모델` 앞 4개 ✓ → `추론 강도 >`(그 모델 것만) → `더 많은 모델 >` → 이번 요청에만. */
export function ModelMenu({ choice, value, onPick, onClose, id }: Props) {
  const head = useId();
  const subId = useId();
  const { ref, subRef, sub, open, onKeyDown } = useSubMenu(onClose);
  // cli 의 `CLI 기본값`(null)은 목록에 없어 어느 모델에도 ✓ 가 없다. http 의 null 은 첫 모델(백엔드 규칙).
  const model = value.model ?? choice.model ?? (choice.cliDefault ? null : (choice.models[0] ?? null));
  const levels = effortsFor(choice, model);
  const effort = value.effort ?? fitEffort(levels, choice.effort);
  const short = (m: string) => choice.shorts?.[m] ?? m;
  const choose = (v: Value) => {
    onClose();
    onPick(v);
  };
  const modelOpt = (m: string): Opt => ({
    key: m,
    label: short(m),
    on: m === model,
    pick: () => choose({ model: m, effort: fitEffort(effortsFor(choice, m), effort) }),
  });
  const subOpts =
    sub === "effort"
      ? levels.map((l) => ({ key: l, label: format(effortKey(l)), on: l === effort, pick: () => choose({ model, effort: l }) }))
      : choice.models.slice(FRONT).map(modelOpt);
  const rows = { subId, onOpen: open };
  return (
    <div className={`${styles.menu} ${styles.end}`}>
      <div ref={ref} id={id} role="menu" aria-label={format("L_AIP_MODEL")} onKeyDown={onKeyDown}>
        <div role="group" aria-labelledby={head}>
          <div id={head} role="presentation" className={styles.head}>
            {format("L_AI_MODEL")}
          </div>
          <Opts opts={choice.models.slice(0, FRONT).map(modelOpt)} />
        </div>
        <hr role="separator" className={styles.rule} />
        {levels.length > 0 && (
          <SubRow kind="effort" label={format("L_AI_EFFORT")} val={effort ? format(effortKey(effort)) : undefined} {...rows} open={sub === "effort"} />
        )}
        {choice.models.length > FRONT && (
          <SubRow
            kind="more"
            label={format("L_AIP_MORE_MODELS")}
            val={model && choice.models.indexOf(model) >= FRONT ? short(model) : undefined}
            {...rows}
            open={sub === "more"}
          />
        )}
        {sub && (
          <div
            ref={subRef}
            id={subId}
            role="menu"
            aria-label={format(sub === "effort" ? "L_AI_EFFORT" : "L_AIP_MORE_MODELS")}
            className={`${styles.menu} ${styles.sub}`}
          >
            <Opts opts={subOpts} />
          </div>
        )}
      </div>
      <p className={styles.note}>{format("L_CONN_NOTE_ONCE")}</p>
    </div>
  );
}
