import { useId, useState } from "react";
import { limits as L, type Brand, type RequiredTextPlacement } from "../../domain";
import { AppError, assetUrl, presets } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import { FontFields } from "./FontField";
import { Group, Row } from "./FormFields";
import type { useFonts } from "./useFonts";
import { TEXT_PLACEMENTS, errorText, fieldLabel, hexError, type Errors } from "./presetDraft";
import form from "./PresetForm.module.css";
import styles from "./BrandKit.module.css";

interface Props {
  brand: Brand;
  errors: Errors;
  /** 최신 brand 로 계산해 합친다(업로드 응답이 늦게 와도 그사이 편집을 덮지 않음). */
  update: (f: (b: Brand) => Partial<Brand>) => void;
  onError: (e: unknown) => void;
  /** 폼(Editor)의 폰트 목록 한 벌 — 저장 때 PC 폰트를 복사한 뒤 폼이 다시 읽는다. */
  fonts: ReturnType<typeof useFonts>;
}

const Remove = ({ name, testId, onClick }: { name: string; testId: string; onClick: () => void }) => (
  <button type="button" className={`${styles.btn} ${styles.remove}`} data-testid={testId} aria-label={format("L_REMOVE_ITEM", { name })} onClick={onClick}>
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
  return (
    <Group title={fieldLabel("brand.logos")}>
      <Row>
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
          <Icon name="plus" />
          {format("L_LOGO_UPLOAD")}
        </label>
        {error && (
          <span className={form.err} data-testid="err-brand.logos">
            {error}
          </span>
        )}
      </Row>
    </Group>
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
    <Group title={fieldLabel("brand.colors")}>
      <Row>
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
          <button type="button" className={styles.btn} data-testid="colorAdd" disabled={!hex || Boolean(error) || brand.colors.length >= L.brandColorsMax} onClick={add}>
            {format("L_COLOR_ADD")}
          </button>
        </div>
        {error && (
          <span className={form.err} data-testid="err-colorHex">
            {error}
          </span>
        )}
      </Row>
    </Group>
  );
}

/** 필수 문구 0~5개(각 1~100자, 줄마다 즉시 검사)·위치. */
function TextsField({ brand, errors, update }: Props) {
  const set = (i: number, v: string) => update((b) => ({ requiredTexts: b.requiredTexts.map((t, j) => (j === i ? v : t)) }));
  const placeId = useId();
  return (
    <Group title={fieldLabel("brand.requiredTexts")}>
      <Row>
        <div className={styles.texts}>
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
            className={styles.btn}
            data-testid="textAdd"
            disabled={brand.requiredTexts.length >= L.requiredTextsMax}
            onClick={() => update((b) => ({ requiredTexts: [...b.requiredTexts, ""] }))}
          >
            <Icon name="plus" />
            {format("L_TEXT_ADD")}
          </button>
        </div>
      </Row>
      <Row name={fieldLabel("brand.requiredTextPlacement")} id={placeId}>
        <select
          id={placeId}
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
      </Row>
    </Group>
  );
}

/** #brand: 로고·색·제목/본문 폰트(업로드·삭제는 고르기 칸의 내 폰트, F20)·필수 문구(F3 브랜드 킷). */
export function BrandKit(props: Props) {
  const { brand, update, fonts } = props;
  return (
    <section className={form.section} data-testid="brand">
      <h2 className={form.heading}>{format("L_SECTION_BRAND")}</h2>
      <LogoField {...props} />
      <ColorField {...props} />
      <Group title={format("L_PRESET_GROUP_FONTS")}>
        <div className={styles.fonts}>
          <FontFields
            title={brand.titleFont}
            body={brand.bodyFont}
            families={fonts.families}
            error={fonts.error}
            onChange={(role, f) => update(() => (role === "title" ? { titleFont: f } : { bodyFont: f }))}
            onFontsChanged={fonts.reload}
          />
        </div>
      </Group>
      <TextsField {...props} />
    </section>
  );
}
