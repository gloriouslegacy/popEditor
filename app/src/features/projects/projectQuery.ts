import type { ProjectMeta } from "../../domain";
import type { ListItem } from "../../ipc";
import type { Language } from "../../ui/messages";

export type SortKey = "recent" | "name";

/** F25: 정렬은 앱을 켜 둔 동안만 유지(화면을 오가도) — 설정에 저장하지 않으니 모듈 값. */
let keptSort: SortKey = "recent";
export const keptSortKey = (): SortKey => keptSort;
export const keepSort = (key: SortKey) => {
  keptSort = key;
};

type Readable = ListItem & { meta: ProjectMeta };

const readable = (item: ListItem): item is Readable => item.meta !== null;

/** F25: 이름에 검색어가 든 것만(대소문자·앞뒤 공백 무시). 빈 칸이면 전체, 검색어가 있으면 손상(meta 없음)은 뺀다. */
export function filter(items: readonly ListItem[], query: string): ListItem[] {
  const q = query.trim().toLocaleLowerCase();
  if (!q) return [...items];
  return items.filter(readable).filter((item) => item.meta.name.toLocaleLowerCase().includes(q));
}

/** F25: `recent` 는 받은 순서(백엔드가 updatedAt 최신 순), `name` 은 화면 언어 순 → 같으면 최신 수정 순. 손상은 늘 맨 뒤. */
export function sortItems(items: readonly ListItem[], key: SortKey, lang: Language): ListItem[] {
  const ok = items.filter(readable);
  if (key === "name") {
    const collator = new Intl.Collator(lang);
    ok.sort(
      (a, b) =>
        collator.compare(a.meta.name, b.meta.name) ||
        Date.parse(b.meta.updatedAt) - Date.parse(a.meta.updatedAt),
    );
  }
  return [...ok, ...items.filter((item) => !readable(item))];
}
