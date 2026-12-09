import { useEffect } from "react";
import { DesignView, useLayouts, type LayoutDeps } from "../../canvas";
import { AppError, log, type TemplateItem } from "../../ipc";
import { format } from "../../ui/messages";
import styles from "./TemplateGallery.module.css";

type Orientation = TemplateItem["orientation"];

// shortcut: 문구를 임시 상수로 둠(messages.ko.json 은 다른 발주가 고치는 중), 키를 카탈로그로 옮기면 format 으로 바꾼다.
const TEXT = {
  title: "템플릿",
  auto: "프롬프트로 자동 선택",
  autoNote: "프롬프트에 맞춰 프리셋 방향의 템플릿을 고릅니다.",
  chosenNote: (name: string) => `직접 고른 ${name} 템플릿을 사용합니다.`,
  builtin: (orient: string) => `기본 템플릿, ${orient}`,
  mine: "내 템플릿",
  mineGroup: (orient: string) => `내 템플릿, ${orient}`,
  diff: " (프리셋과 방향 다름)",
  mineEmpty: "저장한 템플릿이 없습니다.",
  mineHint: "편집 화면에서 시안을 내 템플릿으로 저장할 수 있습니다.",
};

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
      <DesignView design={item.design} layouts={layouts} urlOf={noAsset} label={item.name} placeholders />
    </span>
  );
}

type GroupProps = { title: string; diff: boolean; items: TemplateItem[] } & Pick<Props, "selectedId" | "onSelect" | "layout">;

function Group({ title, diff, items, selectedId, onSelect, layout }: GroupProps) {
  return (
    <div className={styles.group}>
      <h3 className={styles.sub}>
        {title}
        {diff && <span className={styles.diff}>{TEXT.diff}</span>}
      </h3>
      <div className={styles.grid}>
        {items.map((t) => (
          <button
            key={t.id}
            type="button"
            className={styles.tpl}
            aria-label={t.name}
            title={t.name}
            aria-pressed={t.id === selectedId}
            onClick={() => onSelect(t.id)}
          >
            <Thumb item={t} layout={layout} />
            <span className={styles.name}>{t.name}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/** 템플릿 갤러리(F4 #tpls #autoT #tplNote): 기본·내 템플릿을 방향별로 묶고, 프리셋과 방향이 다른 묶음에 표시한다. */
export function TemplateGallery({ templates, presetOrientation, selectedId, onSelect, layout }: Props) {
  const chosen = templates.find((t) => t.id === selectedId);
  const groups = (builtin: boolean, title: (orient: string) => string) =>
    ORIENTS.map((o) => ({ o, items: templates.filter((t) => t.builtin === builtin && t.orientation === o) }))
      .filter((g) => g.items.length > 0)
      .map(({ o, items }) => (
        <Group
          key={o}
          title={title(format(ORIENT_KEY[o]))}
          diff={differs(o, presetOrientation)}
          items={items}
          selectedId={selectedId}
          onSelect={onSelect}
          layout={layout}
        />
      ));
  const mine = groups(false, TEXT.mineGroup);
  // 자동을 끄면 프리셋 방향의 첫 템플릿을 직접 고른 것으로 한다.
  const firstFit = () => (templates.find((t) => !differs(t.orientation, presetOrientation)) ?? templates[0])?.id;
  return (
    <section className={styles.gallery}>
      <div className={styles.head}>
        <h2>{TEXT.title}</h2>
        <label className={styles.auto}>
          <input
            type="checkbox"
            data-testid="autoT"
            checked={selectedId === null}
            onChange={(e) => onSelect(e.target.checked ? null : (firstFit() ?? null))}
          />
          {TEXT.auto}
        </label>
      </div>
      <p className={styles.note} data-testid="tplNote">
        {selectedId === null ? TEXT.autoNote : chosen && TEXT.chosenNote(chosen.name)}
      </p>
      <div data-testid="tpls">
        {groups(true, TEXT.builtin)}
        {mine.length > 0 ? (
          mine
        ) : (
          <div className={styles.group}>
            <h3 className={styles.sub}>{TEXT.mine}</h3>
            <p>{TEXT.mineEmpty}</p>
            <p>{TEXT.mineHint}</p>
          </div>
        )}
      </div>
    </section>
  );
}
