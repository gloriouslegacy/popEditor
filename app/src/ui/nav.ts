export type ScreenId = "home" | "projects" | "presets" | "generate" | "editor" | "export" | "settings";

/** shell 이 화면 컴포넌트에 넘기는 값(features 는 shell 을 import 할 수 없어 여기 둔다). */
export interface ScreenProps {
  title: string;
  /** 열린 프로젝트. 없으면 undefined. */
  projectId?: string;
  /** 화면을 바꾼다. projectId 를 주면 그 프로젝트가 열린 프로젝트가 되고, 빼면 열린 프로젝트를 그대로 둔다. */
  navigate: (to: ScreenId, projectId?: string) => void;
}
