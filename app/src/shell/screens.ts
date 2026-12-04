import type { ComponentType } from "react";
import { Placeholder } from "../ui/Placeholder";

export type ScreenId = "home" | "projects" | "presets" | "generate" | "editor" | "export" | "settings";

export interface Screen {
  id: ScreenId;
  label: string;
  icon: string;
  /** 사이드바 위 그룹(main) 또는 아래 그룹(bottom, 등록표 끝에 둔다). */
  group: "main" | "bottom";
  component: ComponentType<{ title: string }>;
}

/** 화면 등록표(명세 공통 "앱 창"). 새 화면 = feature 폴더 + 여기 1줄. 아직 없는 화면은 Placeholder. */
export const SCREENS: readonly Screen[] = [
  { id: "home", label: "홈", icon: "⌂", group: "main", component: Placeholder },
  { id: "projects", label: "프로젝트", icon: "▦", group: "main", component: Placeholder },
  { id: "presets", label: "프리셋", icon: "☰", group: "main", component: Placeholder },
  { id: "generate", label: "시안 생성", icon: "✦", group: "main", component: Placeholder },
  { id: "editor", label: "편집", icon: "✎", group: "main", component: Placeholder },
  { id: "export", label: "출력", icon: "⇪", group: "main", component: Placeholder },
  { id: "settings", label: "설정", icon: "⚙︎", group: "bottom", component: Placeholder },
];
