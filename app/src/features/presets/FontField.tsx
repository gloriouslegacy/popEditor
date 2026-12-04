import { useEffect, useState } from "react";
import type { FontRef } from "../../domain";
import { fonts } from "../../ipc";
import { format } from "../../ui/messages";
import { errorText, fieldLabel } from "./presetDraft";
import form from "./PresetForm.module.css";

type Role = "title" | "body";

interface PickerProps {
  role: Role;
  value: FontRef;
  /** null = 목록을 읽는 중(없는 폰트 표시를 아직 하지 않음). */
  families: fonts.FontFamily[] | null;
  onChange: (f: FontRef) => void;
}

/** 업로드 폰트는 출처를 항상 함께 보인다(F11). */
const familyLabel = (f: fonts.FontFamily) => (f.source === "upload" ? format("L_FONT_UPLOADED", { name: f.family }) : f.family);

/** 패밀리 + 굵기 select. 목록에 없는 저장값은 "(없음)" 으로 남겨 둔다(렌더는 Pretendard 로 대체, F11). */
function FontPicker({ role, value, families, onChange }: PickerProps) {
  const field = role === "title" ? "brand.titleFont" : "brand.bodyFont";
  const fam = families?.find((f) => f.family === value.family);
  const known = (ok: boolean, name: string | number) => (ok || families === null ? String(name) : format("L_FONT_MISSING", { name }));
  const weights = fam?.weights.includes(value.weight) ? fam.weights : [value.weight, ...(fam?.weights ?? [])];
  const pick = (family: string) => {
    const ws = families?.find((f) => f.family === family)?.weights ?? [];
    onChange({ family, weight: ws.includes(value.weight) ? value.weight : ws[0] });
  };
  return (
    <div className={form.field}>
      <span className={form.label}>{fieldLabel(field)}</span>
      <div className={form.row}>
        <select
          className={form.input}
          aria-label={fieldLabel(field)}
          data-testid={`${role}Font`}
          value={value.family}
          onChange={(e) => pick(e.target.value)}
        >
          {!fam && <option value={value.family}>{known(false, value.family)}</option>}
          {families?.map((f) => (
            <option key={f.family} value={f.family}>
              {familyLabel(f)}
            </option>
          ))}
        </select>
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

/** 제목·본문 폰트(#titleFont #titleWeight #bodyFont #bodyWeight). 목록(fonts.list) 실패는 이 구획에 보인다. */
export function FontFields({ title, body, onChange }: { title: FontRef; body: FontRef; onChange: (role: Role, f: FontRef) => void }) {
  const [families, setFamilies] = useState<fonts.FontFamily[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    fonts.list().then(
      (f) => live && setFamilies(f),
      (e) => live && setError(errorText(e)),
    );
    return () => {
      live = false;
    };
  }, []);
  return (
    <>
      <FontPicker role="title" value={title} families={families} onChange={(f) => onChange("title", f)} />
      <FontPicker role="body" value={body} families={families} onChange={(f) => onChange("body", f)} />
      {error && (
        <span className={form.err} data-testid="err-fonts">
          {error}
        </span>
      )}
    </>
  );
}
