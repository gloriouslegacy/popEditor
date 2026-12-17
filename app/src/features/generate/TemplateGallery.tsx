import { useEffect } from "react";
import { DesignView, useLayouts, type LayoutDeps } from "../../canvas";
import { AppError, log, type TemplateItem } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import styles from "./TemplateGallery.module.css";

type Orientation = TemplateItem["orientation"];

const ORIENTS: Orientation[] = ["portrait", "landscape", "square"];
const ORIENT_KEY = { landscape: "L_ORIENT_LANDSCAPE", portrait: "L_ORIENT_PORTRAIT", square: "L_ORIENT_SQUARE" } as const;

/** 템플릿 이미지는 늘 빈 자리(core from_design·기본 10종 검사)라 자산 주소를 쓰지 않는다. */
const noAsset = () => "";

interface Props {
  /** ipc templates.list 결과(기본 10종 → 내 템플릿). */
  templates: TemplateItem[];
  /** 지금 프리셋의 방향. null = 프리셋 없음(방향 다름을 표시하지 않음). */
  presetOrientation: Orientation | null;
  /** null = 프롬프트로 자동 선택. */
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  /** 썸네일 레이아웃(fetch = ipc fonts.layout, 폰트 주소·버전은 부르는 쪽). */
  layout: LayoutDeps;
}

/** 정사각 프리셋은 세로·가로 모두 대상이라(F5) 방향 다름을 표시하지 않는다. */
const differs = (o: Orientation, preset: Orientation | null) => preset !== null && preset !== "square" && o !== preset;

/** 기본 템플릿 이름은 문구 키(F14), 내 템플릿 이름은 사용자 글 그대로. */
const label = (t: TemplateItem) => (t.builtin ? format(t.name) : t.name);

/** 썸네일 한 장. 레이아웃이 오기 전·실패 때는 글자 없이 도형·자리 표시만 그린다. */
function Thumb({ item, layout }: { item: TemplateItem; layout: LayoutDeps }) {
  const { layouts, error } = useLayouts(item.design, layout);
  // AppError 는 백엔드·ipc 가 이미 남겼다(D6-1). 글꼴 로드 실패처럼 그 밖의 값만 여기서 한 줄.
  useEffect(() => {
    if (error && !(error instanceof AppError)) log.warn(`generate template_thumb E_FONT_LOAD id=${item.id}`);
  }, [error, item.id]);
  const { w, h } = item.design.canvas;
  return (
    <span className={h > w ? `${styles.thumb} ${styles.tall}` : styles.thumb} style={{ aspectRatio: `${w} / ${h}` }}>
      <DesignView design={item.design} layouts={layouts} urlOf={noAsset} label={label(item)} placeholders />
    </span>
  );
}

type GroupProps = { title: string; diff: boolean; items: TemplateItem[] } & Pick<Props, "selectedId" | "onSelect" | "layout">;

function Group({ title, diff, items, selectedId, onSelect, layout }: GroupProps) {
  return (
    <div className={styles.group}>
      <h3 className={styles.sub}>
        {title}
        {diff && <span className={styles.diff}> {format("L_TPL_ORIENT_DIFF")}</span>}
      </h3>
      <div className={styles.grid}>
        {items.map((t) => (
          <button
            key={t.id}
            type="button"
            className={styles.tpl}
            aria-label={label(t)}
            title={label(t)}
            aria-pressed={t.id === selectedId}
            onClick={() => onSelect(t.id)}
          >
            <Thumb item={t} layout={layout} />
            <span className={styles.name}>{label(t)}</span>
            {t.id === selectedId && (
              <span className={styles.mark}>
                <Icon name="check" />
              </span>
            )}
          </button>
        ))}
      </div>
    </div>
  );
}

/** 템플릿 갤러리(F4 #tpls #autoT #tplNote): 기본·내 템플릿을 방향별로 묶고, 프리셋과 방향이 다른 묶음에 표시한다. */
export function TemplateGallery({ templates, presetOrientation, selectedId, onSelect, layout }: Props) {
  const chosen = templates.find((t) => t.id === selectedId);
  const groups = (builtin: boolean, titleKey: string) =>
    ORIENTS.map((o) => ({ o, items: templates.filter((t) => t.builtin === builtin && t.orientation === o) }))
      .filter((g) => g.items.length > 0)
      .map(({ o, items }) => (
        <Group
          key={o}
          title={format(titleKey, { orient: format(ORIENT_KEY[o]) })}
          diff={differs(o, presetOrientation)}
          items={items}
          selectedId={selectedId}
          onSelect={onSelect}
          layout={layout}
        />
      ));
  const mine = groups(false, "L_TPL_MINE_GROUP");
  // 자동을 끄면 프리셋 방향의 첫 템플릿을 직접 고른 것으로 한다.
  const firstFit = () => (templates.find((t) => !differs(t.orientation, presetOrientation)) ?? templates[0])?.id;
  return (
    <section className={styles.gallery}>
      <div className={styles.head}>
        <h2>{format("L_TPL_TITLE")}</h2>
        <label className={styles.auto}>
          <input
            type="checkbox"
            data-testid="autoT"
            checked={selectedId === null}
            onChange={(e) => onSelect(e.target.checked ? null : (firstFit() ?? null))}
          />
          {format("L_TPL_AUTO")}
        </label>
      </div>
      <p className={styles.note} data-testid="tplNote">
        {selectedId === null ? format("I_TPL_AUTO_NOTE") : chosen && format("I_TPL_CHOSEN_NOTE", { name: label(chosen) })}
      </p>
      <div data-testid="tpls">
        {groups(true, "L_TPL_BUILTIN_GROUP")}
        {mine.length > 0 ? (
          mine
        ) : (
          <div className={styles.group}>
            <h3 className={styles.sub}>{format("L_TPL_MINE")}</h3>
            <p className={styles.note}>{format("I_TPL_MINE_EMPTY")}</p>
            <p className={styles.note}>{format("I_TPL_MINE_HINT")}</p>
          </div>
        )}
      </div>
    </section>
  );
}
