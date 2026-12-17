import { useEffect, useId, useState } from "react";
import { app, asAppError, settings, update, type AppError } from "../../ipc";
import { Icon, type IconName } from "../../ui/Icon";
import { format, formatError } from "../../ui/messages";
import { Group, Switch, useGeneralSave } from "./GeneralSection";
import { NoticesRow } from "./NoticesDialog";
import styles from "./Sections.module.css";

type Found = Extract<update.UpdateCheck, { status: "available" }>;
type CheckState = update.UpdateCheck | { status: "checking" } | null;

/** 확인 결과 줄: 글 키 · 아이콘 · 아이콘 색(색만으로 알리지 않게 아이콘 모양과 글이 함께 다르다). */
const CHECK_VIEW: Record<NonNullable<CheckState>["status"], [string, IconName?, string?]> = {
  checking: ["I_UPDATE_CHECKING"],
  none: ["I_UPDATE_LATEST", "check", styles.ok],
  available: ["I_UPDATE_NEW", "up", styles.acc],
  failed: ["I_UPDATE_CHECK_FAILED", "warning", styles.bad],
};

function CheckLine({ check }: { check: CheckState }) {
  const [key, icon, tone] = check ? CHECK_VIEW[check.status] : [];
  return (
    <div>
      <span className={styles.msg} role="status">
        {icon && (
          <span className={tone}>
            <Icon name={icon} />
          </span>
        )}
        {key && format(key, check?.status === "available" ? { version: check.version } : undefined)}
      </span>
      {check?.status === "failed" && <small className={styles.sub}>{format("I_UPDATE_CHECK_FAIL_NEXT")}</small>}
    </div>
  );
}

/** 설정 창 `정보` 절(F12·F1·F21): 버전 · 업데이트(지금 확인·자동 확인) · 오픈 소스. 새 버전 알림줄은 부른 쪽(shell) 몫이다. */
export function AboutSection({ onUpdateFound }: { onUpdateFound: (info: Found) => void }) {
  const { general, saving, error, save } = useGeneralSave();
  const [version, setVersion] = useState<string | AppError>("");
  const [check, setCheck] = useState<CheckState>(null);
  const [linkError, setLinkError] = useState<AppError | null>(null);
  const id = useId();

  useEffect(() => {
    app.version().then(
      (v) => setVersion(v),
      (e: unknown) => setVersion(asAppError(e, "app_version", "settings")),
    );
  }, []);

  const checkNow = () => {
    if (check?.status === "checking") return;
    setCheck({ status: "checking" });
    // ipc 실패(E_IPC 등)는 call 이 로그를 남겼고, 화면에는 확인 실패와 같이 보인다(shell 시작 확인과 같은 규칙).
    void update
      .check()
      .catch((): update.UpdateCheck => ({ status: "failed" }))
      .then((result) => {
        if (result.status === "available") onUpdateFound(result);
        setCheck(result);
      });
  };
  const openSource = () => {
    setLinkError(null);
    void settings.openLink("source").catch((e: unknown) => setLinkError(asAppError(e, "settings_open_link", "settings")));
  };
  const shownError = error ?? linkError;

  return (
    <div className={styles.section} data-testid="aboutSection">
      <p className={styles.version}>{typeof version === "string" ? version && format("L_ABOUT_VERSION", { version }) : formatError(version)}</p>
      <Group title="L_GENERAL_GROUP_UPDATE">
        <li>
          <CheckLine check={check} />
          <button type="button" className={styles.btn} aria-disabled={check?.status === "checking"} onClick={checkNow}>
            {format("L_ABOUT_CHECK")}
          </button>
        </li>
        {general && (
          <li>
            <div>
              <span id={`${id}a`}>{format("L_ABOUT_AUTO_UPDATE")}</span>
              <small id={`${id}d`} className={styles.sub}>
                {format("L_ABOUT_AUTO_UPDATE_HINT")}
              </small>
            </div>
            <Switch
              on={general.autoUpdate}
              labelledBy={`${id}a`}
              describedBy={`${id}d`}
              busy={saving}
              onToggle={() => save({ autoUpdate: !general.autoUpdate })}
            />
          </li>
        )}
      </Group>
      <Group title="L_ABOUT_SOURCE">
        <NoticesRow />
        <li>
          <span>{format("L_ABOUT_SOURCE_CODE")}</span>
          <button type="button" className={styles.link} onClick={openSource}>
            {format("L_ABOUT_SOURCE_LINK")}
          </button>
        </li>
      </Group>
      {shownError && (
        <p className={styles.err} role="alert">
          {formatError(shownError)}
        </p>
      )}
    </div>
  );
}
