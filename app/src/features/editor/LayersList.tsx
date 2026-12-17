import type { Element } from "../../domain";
import { formatCount } from "../../ui/format";
import { format } from "../../ui/messages";
import css from "./Panels.module.css";

/** 줄 이름: 텍스트는 첫 줄(비면 "텍스트"), 그 밖은 종류. */
function nameOf(el: Element): string {
  if (el.kind === "text") return el.text.split("\n")[0].trim() || format("L_FIELD_TEXT");
  return format(el.kind === "image" ? "L_KIND_IMAGE" : "L_KIND_SHAPE");
}

interface Props {
  elements: readonly Element[];
  selected: string | null;
  onSelect: (id: string) => void;
}

/** 요소 목록(F8, #layers): 머리에 개수, 겹침 순서 = 배열 역순(맨 위 요소가 첫 줄) 표시만, 누르면 선택. */
export function LayersList({ elements, selected, onSelect }: Props) {
  return (
    <section className={css.layers}>
      <h2 className={css.head}>{format("L_LAYERS")}</h2>
      <small className={css.count}>{format("L_LAYERS_COUNT", { n: formatCount(elements.length) })}</small>
      {elements.length === 0 ? (
        <p className={css.empty}>{format("I_LAYERS_EMPTY")}</p>
      ) : (
        <ul className={css.list}>
          {[...elements].reverse().map((el) => (
            <li key={el.id}>
              <button type="button" className={css.layer} aria-pressed={el.id === selected} onClick={() => onSelect(el.id)}>
                {nameOf(el)}
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
