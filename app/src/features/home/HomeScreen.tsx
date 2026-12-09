import { Icon } from "../../ui/Icon";
import { format } from "../../ui/messages";
import type { ScreenProps } from "../../ui/nav";
import styles from "./Home.module.css";
import { RecentProjects } from "./RecentProjects";

/** 작업 흐름 4단계. id 는 누르면 갈 화면이자 아이콘 이름. */
const STEPS = [
  { id: "presets", label: "L_HOME_STEP_PRESETS", note: "I_HOME_STEP_PRESETS" },
  { id: "generate", label: "L_SCREEN_GENERATE", note: "I_HOME_STEP_GENERATE" },
  { id: "editor", label: "L_SCREEN_EDITOR", note: "I_HOME_STEP_EDITOR" },
  { id: "export", label: "L_SCREEN_EXPORT", note: "I_HOME_STEP_EXPORT" },
] as const;

/** 홈 화면(명세 공통 "홈"): 새 시안 만들기 · 작업 흐름 · 최근 프로젝트. */
export function HomeScreen({ title, navigate }: ScreenProps) {
  return (
    <div className={styles.screen}>
      <div className={styles.head}>
        <h1>{title}</h1>
        <button type="button" className={styles.primary} onClick={() => navigate("generate")}>
          {format("L_HOME_NEW")}
        </button>
      </div>
      <section>
        <h2>{format("L_HOME_FLOW")}</h2>
        <ol className={styles.flow}>
          {STEPS.map(({ id, label, note }, i) => (
            <li key={id}>
              {i > 0 && <Icon name="right" />}
              <button type="button" className={styles.step} onClick={() => navigate(id)}>
                <Icon name={id} />
                <span className={styles.name}>{format(label)}</span> <span className={styles.note}>{format(note)}</span>
              </button>
            </li>
          ))}
        </ol>
      </section>
      <RecentProjects navigate={navigate} />
    </div>
  );
}
