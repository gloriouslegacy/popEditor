import type { ComponentType } from "react";
import { EditorScreen } from "../features/editor";
import { ExportScreen } from "../features/export";
import { GenerateScreen } from "../features/generate";
import { HomeScreen } from "../features/home";
import { PresetsScreen } from "../features/presets";
import { ProjectsScreen } from "../features/projects";
import { format } from "../ui/messages";
import type { ScreenId, ScreenProps } from "../ui/nav";
import { Placeholder } from "../ui/Placeholder";

export type { ScreenId };

export interface Screen {
  id: ScreenId;
  /** 화면 라벨의 카탈로그 키(messages.ko.json `L_SCREEN_*`). */
  labelKey: string;
  /** labelKey 를 format 으로 읽은 표시 문구(읽을 때마다 카탈로그 조회). */
  readonly label: string;
  /** 탭 줄 왼쪽(main) 또는 오른쪽 끝(bottom, 등록표 끝에 둔다). */
  group: "main" | "bottom";
  /** true 면 열린 프로젝트가 있어야 component 를 보인다(없으면 NoProject 안내). */
  needsProject?: boolean;
  component: ComponentType<ScreenProps>;
}

/** 화면 등록표(명세 공통 "앱 창"). 새 화면 = feature 폴더 + 여기 1줄. 아직 없는 화면은 Placeholder. */
export const SCREENS: readonly Screen[] = (
  [
    { id: "home", labelKey: "L_SCREEN_HOME", group: "main", component: HomeScreen },
    { id: "projects", labelKey: "L_SCREEN_PROJECTS", group: "main", component: ProjectsScreen },
    { id: "presets", labelKey: "L_SCREEN_PRESETS", group: "main", component: PresetsScreen },
    { id: "generate", labelKey: "L_SCREEN_GENERATE", group: "main", component: GenerateScreen },
    { id: "editor", labelKey: "L_SCREEN_EDITOR", group: "main", needsProject: true, component: EditorScreen },
    { id: "export", labelKey: "L_SCREEN_EXPORT", group: "main", needsProject: true, component: ExportScreen },
    { id: "settings", labelKey: "L_SCREEN_SETTINGS", group: "bottom", component: Placeholder },
  ] as const
).map((s) => ({
  ...s,
  get label() {
    return format(s.labelKey);
  },
}));
