import { useState } from "react";
import { limits as L, type Brand, type RequiredTextPlacement } from "../../domain";
import { AppError, assetUrl, presets } from "../../ipc";
import { format } from "../../ui/messages";
import { FontFields } from "./FontField";
import { FontList } from "./FontList";
import { useFonts } from "./useFonts";
import { TEXT_PLACEMENTS, errorText, fieldLabel, hexError, type Errors } from "./presetDraft";
import form from "./PresetForm.module.css";
import styles from "./BrandKit.module.css";

interface Props {
  brand: Brand;
  errors: Errors;
  /** 최신 brand 로 계산해 합친다(업로드 응답이 늦게 와도 그사이 편집을 덮지 않음). */
  update: (f: (b: Brand) => Partial<Brand>) => void;
  onError: (e: unknown) => void;
}

const Remove = ({ name, testId, onClick }: { name: string; testId: string; onClick: () => void }) => (
  <button type="button" className={styles.remove} data-testid={testId} aria-label={format("L_REMOVE_ITEM", { name })} onClick={onClick}>
    {format("L_REMOVE")}
  </button>
);

const without = <T,>(list: T[], i: number) => list.filter((_, j) => j !== i);

/** 로고 0~5개: 업로드(presets.addLogo)·미리보기(img, SVG 도)·삭제. 업로드 실패는 이 구획에(hint 포함). */
function LogoField({ brand, update, onError }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const upload = (file: File) => {
    setBusy(true);
    setError(null);
    presets
      .addLogo(file)
      .then((r) => update((b) => (b.logos.includes(r.key) ? {} : { logos: [...b.logos, r.key] })))
      .catch((e) => (e instanceof AppError ? setError(errorText(e)) : onError(e)))
      .finally(() => setBusy(false));
  };
  const label = fieldLabel("brand.logos");
  return (
    <div className={form.field}>
      <span className={form.label}>{label}</span>
      <ul className={styles.list} data-testid="logos">
        {brand.logos.map((key, i) => {
          const name = format("L_LOGO_ALT", { n: i + 1 });
          return (
            <li key={key} className={styles.logo}>
              <img className={styles.thumb} src={assetUrl("preset", key)} alt={name} />
              <Remove name={name} testId={`logo-del-${i}`} onClick={() => update((b) => ({ logos: without(b.logos, i) }))} />
            </li>
          );
        })}
      </ul>
      <label className={styles.drop}>
        {format("L_LOGO_UPLOAD")}
        <input
          type="file"
          accept=".png,.jpg,.jpeg,.svg"
          data-testid="logoFile"
          disabled={busy || brand.logos.length >= L.brandLogosMax}
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) upload(file);
          }}
        />
      </label>
      {error && (
        <span className={form.err} data-testid="err-brand.logos">
          {error}
        </span>
      )}
    </div>
  );
}

/** 색 HEX 0~12개: 입력 즉시 검사(E_FORMAT)·추가·견본·삭제. */
function ColorField({ brand, update }: Props) {
  const [hex, setHex] = useState("");
  const error = hexError(hex);
  const add = () => {
    update((b) => ({ colors: [...b.colors, hex] }));
    setHex("");
  };
  return (
    <div className={form.field}>
      <span className={form.label}>{fieldLabel("brand.colors")}</span>
      <ul className={styles.list} data-testid="colors">
        {brand.colors.map((c, i) => (
          <li key={`${i}:${c}`} className={styles.color}>
            <span className={styles.swatch} style={{ background: c }} />
            {c}
            <Remove name={c} testId={`color-del-${i}`} onClick={() => update((b) => ({ colors: without(b.colors, i) }))} />
          </li>
        ))}
      </ul>
      <div className={`${form.row} ${styles.addColor}`}>
        <label className={form.label}>
          {format("L_COLOR_HEX")}
          <input
            className={form.input}
            data-testid="colorHex"
            value={hex}
            aria-invalid={Boolean(error)}
            onChange={(e) => setHex(e.target.value)}
          />
        </label>
        <button type="button" data-testid="colorAdd" disabled={!hex || Boolean(error) || brand.colors.length >= L.brandColorsMax} onClick={add}>
          {format("L_COLOR_ADD")}
        </button>
      </div>
      {error && (
        <span className={form.err} data-testid="err-colorHex">
          {error}
        </span>
      )}
    </div>
  );
}

/** 필수 문구 0~5개(각 1~100자, 줄마다 즉시 검사)·위치. */
function TextsField({ brand, errors, update }: Props) {
  const set = (i: number, v: string) => update((b) => ({ requiredTexts: b.requiredTexts.map((t, j) => (j === i ? v : t)) }));
  return (
    <div className={`${styles.texts} ${styles.group}`}>
      <span className={form.label}>{fieldLabel("brand.requiredTexts")}</span>
      {brand.requiredTexts.map((t, i) => {
        const err = errors[`brand.requiredTexts.${i}`];
        const name = format("L_TEXT_ITEM", { n: i + 1 });
        return (
          <div key={i} className={form.field}>
            <div className={form.row}>
              <input
                className={form.input}
                data-testid={`text-${i}`}
                aria-label={name}
                value={t}
                aria-invalid={Boolean(err)}
                onChange={(e) => set(i, e.target.value)}
              />
              <Remove name={name} testId={`text-del-${i}`} onClick={() => update((b) => ({ requiredTexts: without(b.requiredTexts, i) }))} />
            </div>
            {err && (
              <span className={form.err} data-testid={`err-text-${i}`}>
                {err}
              </span>
            )}
          </div>
        );
      })}
      <button
        type="button"
        data-testid="textAdd"
        disabled={brand.requiredTexts.length >= L.requiredTextsMax}
        onClick={() => update((b) => ({ requiredTexts: [...b.requiredTexts, ""] }))}
      >
        {format("L_TEXT_ADD")}
      </button>
      <label className={form.label}>
        {fieldLabel("brand.requiredTextPlacement")}
        <select
          className={form.input}
          data-testid="textPlace"
          value={brand.requiredTextPlacement}
          onChange={(e) => update(() => ({ requiredTextPlacement: e.target.value as RequiredTextPlacement }))}
        >
          {TEXT_PLACEMENTS.map(([p, key]) => (
            <option key={p} value={p}>
              {format(key)}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}

/** #brand: 로고·색·폰트 목록/업로드(F11)·제목/본문 폰트·필수 문구(F3 브랜드 킷). 폰트 목록은 여기서 한 번 읽어 나눠 준다. */
export function BrandKit(props: Props) {
  const { brand, update, onError } = props;
  const { families, error, reload } = useFonts();
  return (
    <section className={`${form.section} ${styles.brand}`} data-testid="brand">
      <h2 className={form.heading}>{format("L_SECTION_BRAND")}</h2>
      <LogoField {...props} />
      <ColorField {...props} />
      <FontList families={families} reload={reload} onError={onError} />
      <FontFields
        title={brand.titleFont}
        body={brand.bodyFont}
        families={families}
        error={error}
        onChange={(role, f) => update(() => (role === "title" ? { titleFont: f } : { bodyFont: f }))}
      />
      <TextsField {...props} />
    </section>
  );
}
