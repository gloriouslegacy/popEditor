import type { fonts } from "../../ipc";
import { format } from "../../ui/messages";
import { FontPicker, type FontPick } from "../fontPick";
import { fieldLabel } from "./presetDraft";
import form from "./PresetForm.module.css";

type Role = "title" | "body";

interface RowProps {
  role: Role;
  value: FontPick;
  /** null = 목록을 읽는 중(없는 폰트 표시를 아직 하지 않음). */
  families: fonts.FontFamily[] | null;
  onChange: (f: FontPick) => void;
  onFontsChanged: () => void;
}

/**
 * 폰트 고르기 + 굵기 select. 목록에 없는 저장값은 "(없음)" 으로 남겨 둔다(렌더는 Pretendard 로 대체, F11).
 * 복사 전 PC 값(pcId)은 저장할 때 복사하므로(F20) 굵기는 그 줄의 굵기 하나만 보인다.
 */
function FontRow({ role, value, families, onChange, onFontsChanged }: RowProps) {
  const field = role === "title" ? "brand.titleFont" : "brand.bodyFont";
  const fam = value.pcId ? undefined : families?.find((f) => f.family === value.family);
  const known = (ok: boolean, name: string | number) => (ok || families === null || value.pcId ? String(name) : format("L_FONT_MISSING", { name }));
  const weights = fam?.weights.includes(value.weight) ? fam.weights : [value.weight, ...(fam?.weights ?? [])];
  return (
    <div className={form.field}>
      <span className={form.label}>{fieldLabel(field)}</span>
      <div className={form.row}>
        <FontPicker label={fieldLabel(field)} value={value} families={families} onChange={onChange} onFontsChanged={onFontsChanged} />
        <select
          className={form.input}
          aria-label={format("L_WEIGHT")}
          data-testid={`${role}Weight`}
          value={value.weight}
          onChange={(e) => onChange({ ...value, weight: Number(e.target.value) })}
        >
          {weights.map((w) => (
            <option key={w} value={w}>
              {known(Boolean(fam?.weights.includes(w)), w)}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}

interface Props {
  title: FontPick;
  body: FontPick;
  /** useFonts 의 목록·오류(폼 전체에 한 벌). */
  families: fonts.FontFamily[] | null;
  error: string | null;
  onChange: (role: Role, f: FontPick) => void;
  /** 내 폰트 업로드·삭제 뒤 목록 다시 읽기. */
  onFontsChanged: () => void;
}

/** 제목·본문 폰트(#titleWeight #bodyWeight). 목록(fonts.list) 실패는 이 구획에 보인다. */
export function FontFields({ title, body, families, error, onChange, onFontsChanged }: Props) {
  return (
    <>
      <FontRow role="title" value={title} families={families} onChange={(f) => onChange("title", f)} onFontsChanged={onFontsChanged} />
      <FontRow role="body" value={body} families={families} onChange={(f) => onChange("body", f)} onFontsChanged={onFontsChanged} />
      {error && (
        <span className={form.err} data-testid="err-fonts">
          {error}
        </span>
      )}
    </>
  );
}
