const SPARK = "M6.5 3.5 8 7l3.5 1.5L8 10l-1.5 3.5L5 10 1.5 8.5 5 7zM12.5 1.75v3.5M10.75 3.5h3.5";

/** 16×16 칸에 그리는 선 모양. 메뉴 7개의 이름은 화면 id 와 같다. */
const PATHS = {
  home: "M2 7.5 8 2.5l6 5M3.5 6.5v7h9v-7M6.5 13.5v-4h3v4",
  projects: "M1.75 12.75v-9.5h4.5l1.5 2h6.5v7.5z",
  presets: "M1.75 2.75h12.5v8.5H1.75zM5.5 13.75h5M8 11.25v2.5",
  generate: SPARK,
  editor: "m2.5 13.5.75-3.25 7.5-7.5 2.5 2.5-7.5 7.5zM9 4.5 11.5 7",
  export: "M8 10V2M5 5l3-3 3 3M2.5 9v4.5h11V9",
  settings:
    "M12.5 8a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zM9.75 8a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0z" +
    "M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4",
  up: "m3.5 10 4.5-4.5 4.5 4.5",
  down: "M3.5 6 8 10.5 12.5 6",
  plus: "M8 3v10M3 8h10",
  close: "m4 4 8 8M12 4l-8 8",
  warning: "M8 2.25 14.5 13.5h-13zM8 6.5v3M8 11.5h.01",
  right: "m6 3 5 5-5 5",
  // 점은 반지름 .5 원이라 선 1.5 로 그리면 지름 2.5 가 된다.
  dots: "M4 8a.5.5 0 1 1-1 0 .5.5 0 0 1 1 0zM8.5 8a.5.5 0 1 1-1 0 .5.5 0 0 1 1 0zM13 8a.5.5 0 1 1-1 0 .5.5 0 0 1 1 0z",
  info: "M14.25 8a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0zM8 7.25v4M8 4.75v.01",
  book: "M2.5 3h4A1.5 1.5 0 0 1 8 4.5v9A1.5 1.5 0 0 0 6.5 12h-4zM13.5 3h-4A1.5 1.5 0 0 0 8 4.5v9a1.5 1.5 0 0 1 1.5-1.5h4z",
  "chevron-down": "m4.5 6.5 3.5 3.5 3.5-3.5",
  // 선 1.5·둥근 모서리로 칠하면 4.5~11.5 칸의 모서리 둥근 네모가 된다.
  stop: "M5.25 5.25h5.5v5.5h-5.5z",
  fold: "M2.5 2.5h11v11h-11zM6 2.5v11M11 6 9 8l2 2",
  panel: "M2.5 2.5h11v11h-11zM10 2.5v11",
  sync: "M13 8a5 5 0 0 1-9 3M3 8a5 5 0 0 1 9-3M12 2v3H9M4 14v-3h3",
  undo: "M5.5 2.5 2.5 5.5l3 3M2.5 5.5h7a4 4 0 0 1 0 8H6",
  bold: "M4.5 2.5h4.25a2.75 2.75 0 0 1 0 5.5H4.5zM4.5 8h5a2.75 2.75 0 0 1 0 5.5h-5z",
  check: "m3 8.5 3 3 7-7",
  spark: SPARK,
  minus: "M3 8h10",
  search: "M11.5 7a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zM10.25 10.25l3.25 3.25",
  "align-left": "M2.5 4h11M2.5 8h7M2.5 12h9",
  "align-center": "M2.5 4h11M4.5 8h7M3.5 12h9",
  "align-right": "M2.5 4h11M6.5 8h7M4.5 12h9",
};

const FILLED: ReadonlySet<string> = new Set(["stop"]);

export type IconName = keyof typeof PATHS;

/** 장식용 선 아이콘(ui.md). 뜻은 곁의 글자나 버튼의 aria-label 로 알린다. */
export function Icon({ name }: { name: IconName }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      style={{ flex: "none" }}
    >
      <path d={PATHS[name]} fill={FILLED.has(name) ? "currentColor" : undefined} />
    </svg>
  );
}
