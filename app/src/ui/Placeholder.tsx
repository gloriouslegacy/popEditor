import { format } from "./messages";
import styles from "./Placeholder.module.css";

/** 아직 구현 안 된 화면 자리. */
export function Placeholder({ title }: { title: string }) {
  return (
    <section className={styles.placeholder}>
      <h1 className={styles.title}>{title}</h1>
      <p className={styles.note}>{format("I_PLACEHOLDER")}</p>
    </section>
  );
}
