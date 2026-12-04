import type { ComponentType } from "react";
import { PresetsScreen } from "../features/presets";
import { format } from "../ui/messages";
import { Placeholder } from "../ui/Placeholder";

export type ScreenId = "home" | "projects" | "presets" | "generate" | "editor" | "export" | "settings";

export interface Screen {
  id: ScreenId;
  /** 화면 라벨의 카탈로그 키(messages.ko.json `L_SCREEN_*`). */
  labelKey: string;
  /** labelKey 를 format 으로 읽은 표시 문구(읽을 때마다 카탈로그 조회). */
  readonly label: string;
  icon: string;
  /** 사이드바 위 그룹(main) 또는 아래 그룹(bottom, 등록표 끝에 둔다). */
  group: "main" | "bottom";
  component: ComponentType<{ title: string }>;
}

/** 화면 등록표(명세 공통 "앱 창"). 새 화면 = feature 폴더 + 여기 1줄. 아직 없는 화면은 Placeholder. */
export const SCREENS: readonly Screen[] = (
  [
    { id: "home", labelKey: "L_SCREEN_HOME", icon: "⌂", group: "main", component: Placeholder },
    { id: "projects", labelKey: "L_SCREEN_PROJECTS", icon: "▦", group: "main", component: Placeholder },
    { id: "presets", labelKey: "L_SCREEN_PRESETS", icon: "☰", group: "main", component: PresetsScreen },
    { id: "generate", labelKey: "L_SCREEN_GENERATE", icon: "✦", group: "main", component: Placeholder },
    { id: "editor", labelKey: "L_SCREEN_EDITOR", icon: "✎", group: "main", component: Placeholder },
    { id: "export", labelKey: "L_SCREEN_EXPORT", icon: "⇪", group: "main", component: Placeholder },
    { id: "settings", labelKey: "L_SCREEN_SETTINGS", icon: "⚙︎", group: "bottom", component: Placeholder },
  ] as const
).map((s) => ({
  ...s,
  get label() {
    return format(s.labelKey);
  },
}));
