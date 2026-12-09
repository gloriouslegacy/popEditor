import { format } from "./messages";
import type { ScreenProps } from "./nav";
import styles from "./NoProject.module.css";

/** 열린 프로젝트 없이 편집·출력에 들어갔을 때의 안내(T1.10). */
export function NoProject({ title, navigate }: ScreenProps) {
  return (
    <section className={styles.screen}>
      <h1>{title}</h1>
      <div className={styles.empty}>
        <p>{format("I_NO_PROJECT")}</p>
        <button type="button" className={styles.btn} onClick={() => navigate("projects")}>
          {format("L_PROJECTS_ALL")}
        </button>
      </div>
    </section>
  );
}
