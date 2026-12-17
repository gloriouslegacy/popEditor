import { useEffect, type Ref } from "react";
import { DesignView, useLayouts, type LayoutDeps } from "../../canvas";
import { AppError, log, type Variant } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import styles from "./ResultGallery.module.css";

interface Props {
  variant: Variant;
  /** 0 부터, 이름 A안·B안… */
  index: number;
  provider: string;
  /** 자산 키 → 이미지 주소(첨부는 tmp, 로고는 preset 영역). */
  urlOf: (key: string) => string;
  layout: LayoutDeps;
  /** 지금 고른 카드인가(한 번에 하나). */
  picked: boolean;
  onPick: () => void;
  /** 더블클릭 = `이 시안으로 편집`(앞선 두 클릭이 이미 이 카드를 골랐다). */
  onEdit: () => void;
  ref?: Ref<HTMLButtonElement>;
}

/** 경고 배지 문구 키(F5 출력 3종). 같은 종류는 한 번만. */
function badgeKeys(variant: Variant, fallback: boolean): string[] {
  const kinds = new Set(variant.warnings.map((w) => w.kind));
  return [
    kinds.has("requiredMissing") && "L_WARN_REQUIRED",
    kinds.has("safeMargin") && "L_WARN_SAFE_MARGIN",
    fallback && "L_WARN_FALLBACK",
  ].filter((k) => k !== false);
}

/** 시안 카드 하나(F5 #variants): 미리보기·이름·템플릿·제공자·경고 배지·이미지 텍스트 대체 알림. 누르면(마우스·Enter·Space) 이 시안을 고르기만 한다(F19). */
export function VariantCard({ variant, index, provider, urlOf, layout, picked, onPick, onEdit, ref }: Props) {
  const { layouts, error } = useLayouts(variant.design, layout);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn(`generate variant_card E_FONT_LOAD index=${index}`);
  }, [error, index]);
  const fallback = Object.values(layouts).some((l) => l?.fallback);
  const name = format("L_VARIANT_NAME", { letter: String.fromCharCode(65 + index) });
  const { w, h } = variant.design.canvas;
  // 기본 템플릿 이름은 문구 키(F14), 내 템플릿 이름은 사용자 글 그대로.
  const template = variant.templateId.startsWith("builtin-") ? format(variant.templateName) : variant.templateName;
  return (
    <button
      ref={ref}
      type="button"
      className={picked ? `${styles.card} ${styles.picked}` : styles.card}
      aria-pressed={picked}
      onClick={onPick}
      onDoubleClick={onEdit}
      data-testid="variant"
    >
      <span className={styles.preview} style={{ aspectRatio: `${w} / ${h}` }} aria-hidden="true">
        <DesignView design={variant.design} layouts={layouts} urlOf={urlOf} label={name} />
      </span>
      <b className={styles.name}>
        {picked && <Icon name="check" />}
        {name}
      </b>
      <span className={styles.meta}>{format("L_VARIANT_TEMPLATE", { name: template })}</span>
      <span className={styles.meta}>{format("L_VARIANT_PROVIDER", { name: provider })}</span>
      {variant.imageAsText && <span className={styles.meta}>{format("I_IMAGE_AS_TEXT")}</span>}
      {badgeKeys(variant, fallback).map((k) => (
        <span key={k} className={styles.badge}>
          <Icon name="warning" />
          {format(k)}
        </span>
      ))}
    </button>
  );
}
