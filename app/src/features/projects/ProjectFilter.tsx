import { useId, useRef, useState, type Ref } from "react";
import { limits } from "../../domain";
import type { ListItem } from "../../ipc";
import { format, useLanguage } from "../../ui/messages";
import { Icon } from "../../ui/Icon";
import { filter, keepSort, keptSortKey, sortItems, type SortKey } from "./projectQuery";
import projects from "./Projects.module.css";
import styles from "./ProjectFilter.module.css";

const SORTS: [SortKey, string][] = [
  ["recent", "L_PROJECTS_SORT_RECENT"],
  ["name", "L_PROJECTS_SORT_NAME"],
];

type BarProps = {
  query: string;
  onQuery: (query: string) => void;
  sort: SortKey;
  onSort: (sort: SortKey) => void;
  disabled: boolean;
  searchRef: Ref<HTMLInputElement>;
};

/** F25 검색·정렬 상태. 검색어는 화면 state(떠나면 비움), 정렬은 앱을 켜 둔 동안 유지.
 *  shown = 보일 카드(items 가 null 이면 null), clear = 검색 지우기(칸 비우고 칸으로 포커스). */
export function useProjectFilter(items: ListItem[] | null) {
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState(keptSortKey);
  const onSort = (key: SortKey) => {
    keepSort(key);
    setSort(key);
  };
  const searchRef = useRef<HTMLInputElement>(null);
  const lang = useLanguage();
  const shown = items && sortItems(filter(items, query), sort, lang);
  const clear = () => {
    setQuery("");
    searchRef.current?.focus();
  };
  const bar: BarProps = { query, onQuery: setQuery, sort, onSort, disabled: !items?.length, searchRef };
  return { shown, clear, bar };
}

/** 위 막대 검색 칸·정렬 선택 상자. 검색어는 프로젝트 이름 최대 길이까지만 받는다. */
export function ProjectFilter({ query, onQuery, sort, onSort, disabled, searchRef }: BarProps) {
  const id = useId();
  return (
    <div className={styles.filter}>
      <label htmlFor={`${id}-q`}>{format("L_PROJECTS_SEARCH")}</label>
      <input
        ref={searchRef}
        id={`${id}-q`}
        className={`${styles.field} ${styles.search}`}
        type="search"
        autoComplete="off"
        maxLength={limits.projectNameMaxChars}
        placeholder={format("L_PROJECTS_SEARCH_HINT")}
        value={query}
        onChange={(e) => onQuery(e.target.value)}
        disabled={disabled}
      />
      <label htmlFor={`${id}-sort`}>{format("L_PROJECTS_SORT")}</label>
      <select
        id={`${id}-sort`}
        className={`${styles.field} ${styles.sort}`}
        value={sort}
        onChange={(e) => onSort(e.target.value as SortKey)}
        disabled={disabled}
      >
        {SORTS.map(([key, label]) => (
          <option key={key} value={key}>
            {format(label)}
          </option>
        ))}
      </select>
    </div>
  );
}

/** 검색 결과 0개 안내(프로젝트가 하나도 없을 때의 빈 화면과 다름). */
export function NoMatch({ onClear }: { onClear: () => void }) {
  return (
    <div className={projects.empty}>
      <Icon name="search" />
      <h2>{format("I_PROJECTS_NO_MATCH")}</h2>
      <button type="button" className={`${projects.btn} ${styles.clear}`} onClick={onClear}>
        {format("L_PROJECTS_SEARCH_CLEAR")}
      </button>
    </div>
  );
}
