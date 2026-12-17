import { useId, useState, type ReactNode } from "react";
import type { FontRef } from "../../domain";
import type { AppError, fonts } from "../../ipc";
import { format, formatError } from "../../ui/messages";
import { ensureCopied, FontPicker, type FontPick } from "../fontPick";
import css from "./Panels.module.css";

interface FontProps {
  value: FontRef;
  /** null = 목록을 읽는 중(없는 폰트 표시를 아직 하지 않음). */
  families: fonts.FontFamily[] | null;
  onChange: (f: FontRef) => void;
  /** 내 폰트가 바뀌면(업로드·삭제·PC 복사) 부른다 — 부른 쪽이 families 를 다시 읽고, 실패는 부른 쪽이 남긴다. */
  onFontsChanged: () => Promise<void>;
  lock: FontLock;
  children: ReactNode;
}

/** PC 폰트 복사 중인지 — 편집 화면에 한 벌(useState), 속성 패널·도구 줄이 같이 잠기도록 둘 다 이것을 받는다. */
export type FontLock = readonly [boolean, (copying: boolean) => void];

/**
 * 폰트 고름을 요소에 적용한다(속성 패널·도구 줄 공용). PC 폰트는 적용하는 이 순간 복사하고 복사한 값으로 적용한다(F20) —
 * 복사 중에는 `lock` 으로 두 곳의 폰트·굵기·크기 칸을 잠그고, 실패면 요소를 바꾸지 않고 `error` 문구를 남긴다.
 * 적용은 폰트 칸 하나(setProp)라 그 사이 바뀐 다른 값은 그대로다.
 */
export function useFontApply(onChange: (f: FontRef) => void, onFontsChanged: () => Promise<void>, [copying, setCopying]: FontLock) {
  const [error, setError] = useState<string | null>(null);
  const pick = (p: FontPick) => {
    setError(null);
    if (!p.pcId) return onChange(p);
    setCopying(true);
    ensureCopied(p)
      .then(
        // 목록을 다시 읽은 뒤에 적용해야 캔버스가 새 패밀리를 찾는다. 다시 읽기가 실패해도 복사는 됐으니 적용한다.
        (copied) => {
          const apply = () => onChange(copied);
          return onFontsChanged().then(apply, apply);
        },
        // 오류 file 은 목록 id(hex) — 화면에는 패밀리 이름을 보인다.
        (e: AppError) => setError(formatError({ code: e.code, params: { ...e.params, file: p.family } })),
      )
      .finally(() => setCopying(false));
  };
  return { copying, error, pick };
}

/** 패밀리(폰트 고르기, 한 줄 전체) + 굵기·글자 크기(children) 한 줄. 굵기 목록 = 폰트 목록(F11)의 그 패밀리 굵기, 목록에 없는 저장값은 "(없음)". */
export function FontFields({ value, families, onChange, onFontsChanged, lock, children }: FontProps) {
  const weightId = useId();
  const { copying, error, pick } = useFontApply(onChange, onFontsChanged, lock);
  const fam = families?.find((f) => f.family === value.family);
  const known = (ok: boolean, name: string | number) => (ok || families === null ? String(name) : format("L_FONT_MISSING", { name }));
  const weights = fam?.weights.includes(value.weight) ? fam.weights : [value.weight, ...(fam?.weights ?? [])];
  return (
    <>
      <div className={css.f}>
        <span className={css.label}>{format("L_FIELD_FONT")}</span>
        <div className={css.grow}>
          <FontPicker label={format("L_FIELD_FONT")} value={value} families={families} onChange={pick} onFontsChanged={onFontsChanged} disabled={copying} />
        </div>
      </div>
      {error && (
        <p className={css.err} role="alert">
          {error}
        </p>
      )}
      <div className={`${css.pair} ${css.fontPair}`}>
        <div className={css.f}>
          <label className={css.label} htmlFor={weightId}>
            {format("L_WEIGHT")}
          </label>
          <select
            id={weightId}
            className={css.input}
            value={value.weight}
            disabled={copying}
            onChange={(e) => onChange({ ...value, weight: Number(e.target.value) })}
          >
            {weights.map((w) => (
              <option key={w} value={w}>
                {known(Boolean(fam?.weights.includes(w)), w)}
              </option>
            ))}
          </select>
        </div>
        {children}
      </div>
    </>
  );
}
