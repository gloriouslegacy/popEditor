import { useId, useState, type FormEvent, type KeyboardEvent } from "react";
import { asAppError, settings, type AppError } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { Modal } from "../../ui/Modal";
import { format, formatError } from "../../ui/messages";
import { clearError, getAiState, logout, move, recheck, setEnabled, setModel } from "./aiStore";
import { actName, takeError } from "./KeyCard";
import { cancel, start, submitCode, useLogin } from "./loginStore";
import styles from "./SubCard.module.css";
import { ProviderLogo } from "./usage/ProviderLogo";

type SubId = settings.SubId;
type State = NonNullable<settings.ConnRow["state"]>;
type Ask = "switch" | "logout";
type Btn = { key: string; onClick: () => void; off: boolean; expanded?: boolean };
type Ctx = {
  busy: boolean;
  loginBusy: boolean;
  retry: boolean;
  starting: boolean;
  guide: boolean;
  toggleGuide: () => void;
  ask: (a: Ask) => void;
  runStore: (req: () => Promise<boolean>) => void;
};

const upper = (id: string) => id.toUpperCase();
/** camelCase 상태 → 카탈로그 키(loginNeeded → L_SUB_LOGIN_NEEDED). */
const stateKey = (s: State) => `L_SUB_${s.replace(/[A-Z]/g, (c) => `_${c}`).toUpperCase()}`;
/** 백엔드가 카드 문구 키(params.card)를 실어 보낸 실패는 그 문구로, 나머지는 `코드: 문구`. */
export const cardText = (e: AppError) => (e.params.card ? `${e.code}: ${format(e.params.card)}` : formatError(e));

/** 상태별 버튼(명세 F12 구독 카드). agy 는 로그인·로그아웃 버튼 없이 터미널 안내만(단계 7 실측 전). */
function buttonsFor(id: SubId, state: State, c: Ctx): Btn[] {
  const b = (key: string, onClick: () => void, off = c.busy, expanded?: boolean): Btn => ({ key, onClick, off, expanded });
  const cli = id === "agy" ? null : id;
  const lock = c.busy || c.loginBusy;
  const switchBtn = cli ? [b("L_SUB_SWITCH", () => c.ask("switch"), lock)] : [];
  if (state === "notInstalled") return [b("L_SUB_INSTALL_GUIDE", c.toggleGuide, false, c.guide), b("L_AI_RECHECK", () => void recheck())];
  if (state === "loginNeeded") return cli ? [b(c.retry ? "L_SUB_RETRY" : "L_SUB_LOGIN", () => void start(cli, false), lock)] : [];
  if (state === "loggingIn") return c.loginBusy ? [b("L_SUB_LOGIN_CANCEL", () => void cancel(), c.starting)] : [];
  if (state === "connected") {
    const out = cli ? [b("L_SUB_LOGOUT", () => c.ask("logout"), lock)] : [];
    return [...switchBtn, ...out, b("L_SUB_DISABLE", () => c.runStore(() => setEnabled(id, false)))];
  }
  if (state === "notSubscription" || state === "freeBlocked") return switchBtn;
  if (state === "checkFailed") return [b("L_AI_RECHECK", () => void recheck())];
  if (state === "disabled") return [b("L_SUB_ENABLE", () => c.runStore(() => setEnabled(id, true)))];
  return [];
}

type Props = { id: SubId; conn: settings.ConnRow; index: number; count: number; busy: boolean };

/** 구독 연결 한 줄(F12). 상태·점 색은 백엔드 값, 이 카드의 로그인이 도는 동안만 `로그인하는 중…`(파랑)으로 보인다. */
export function SubCard({ id, conn, index, count, busy }: Props) {
  const login = useLogin();
  const [guide, setGuide] = useState(false);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [local, setLocal] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const name = format(`L_CONN_${upper(id)}`);
  const active = login.conn === id;
  const state: State = active ? "loggingIn" : (conn.state ?? "checking");
  const lamp = active ? "blue" : (conn.lamp ?? "gray");
  const error = login.failed?.conn === id ? login.failed.error : local;
  // aiStore 요청(쓰지 않음·로그아웃)의 실패는 절 위가 아니라 이 카드에 보인다.
  const runStore = async (req: () => Promise<boolean>) => {
    setLocal(null);
    if (await req()) return;
    setLocal(getAiState().error);
    clearError();
  };
  const ctx: Ctx = {
    busy,
    loginBusy: login.conn !== null,
    retry: login.failed?.conn === id,
    starting: login.step === "starting",
    guide,
    toggleGuide: () => setGuide((g) => !g),
    ask: setAsk,
    runStore: (req) => void runStore(req),
  };
  return (
    <li className={styles.card} data-testid={`sub_${id}`}>
      <div className={styles.ord}>
        <span>{index + 1}</span>
        <MoveButton id={id} name={name} dir={-1} disabled={busy || index === 0} />
        <MoveButton id={id} name={name} dir={1} disabled={busy || index === count - 1} />
      </div>
      <div className={styles.name}>
        <ProviderLogo provider={id} />
        <div>
          <b>{name}</b>
          <small>{format(`L_SUB_CLI_${upper(id)}`)}</small>
        </div>
      </div>
      <span className={`${styles.st} ${styles[lamp]}`} data-testid={`state_${id}`} aria-live="polite">
        <i className={styles.dot} aria-hidden="true" />
        {format(stateKey(state))}
      </span>
      <div className={styles.acts} data-testid={`acts_${id}`}>
        {buttonsFor(id, state, ctx).map((b) => (
          <button
            key={b.key}
            type="button"
            className={styles.btn}
            aria-label={format("L_SUB_ACTION", { name, action: format(b.key) })}
            aria-expanded={b.expanded}
            disabled={b.off}
            onClick={b.onClick}
          >
            {format(b.key)}
          </button>
        ))}
      </div>
      {state === "notInstalled" && guide && <Guide keys={[`L_AI_GUIDE_INSTALL_${upper(id)}`, `L_AI_GUIDE_INSTALL_HELP_${upper(id)}`]} />}
      {state === "loginNeeded" && id === "agy" && <Guide keys={["L_AI_GUIDE_LOGIN_AGY"]} />}
      {active && <LoginPanel name={name} errId={error ? errId : undefined} onError={setLocal} />}
      {conn.direct && !active && <CliPick conn={conn} name={name} busy={busy} />}
      {error && (
        <p id={errId} className={`${styles.more} ${styles.err}`} role="alert">
          {cardText(error)}
        </p>
      )}
      {ask && id !== "agy" && <Confirm id={id} name={name} ask={ask} onClose={() => setAsk(null)} runStore={ctx.runStore} />}
    </li>
  );
}

function MoveButton({ id, name, dir, disabled }: { id: SubId; name: string; dir: -1 | 1; disabled: boolean }) {
  const action = format(dir < 0 ? "L_MOVE_UP" : "L_MOVE_DOWN");
  return (
    <button
      type="button"
      className={`${styles.btn} ${styles.icon}`}
      aria-label={format("L_SUB_ACTION", { name, action })}
      title={action}
      disabled={disabled}
      onClick={() => void move(id, dir)}
    >
      <Icon name={dir < 0 ? "up" : "down"} />
    </button>
  );
}

const Guide = ({ keys }: { keys: string[] }) => (
  <div className={`${styles.more} ${styles.panel}`}>
    {keys.map((k) => (
      <p key={k}>{format(k)}</p>
    ))}
  </div>
);

/**
 * CLI 구독의 모델·추론 강도(F2·F12): 모델은 앱 카탈로그만, 맨 위 `CLI 기본값`(= null, 모델 인자 없음). 강도 미지원은 칸을 끄고 `지원 안 함`.
 * ModelPick 은 null 을 첫 모델로 보이므로(HTTP 연결 규칙) 따로 둔다. 바로 저장, 실패하면 aiStore 가 되돌리고 오류는 이 칸 아래.
 */
function CliPick({ conn, name, busy }: { conn: settings.ConnRow; name: string; busy: boolean }) {
  const [failed, setFailed] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const { model, effort, models, efforts } = conn.choice;
  const save = async (m: string | null, e: settings.Effort | null) => {
    setFailed(null);
    if (!(await setModel(conn.id, m, e))) setFailed(takeError());
  };
  const common = { className: styles.input, "aria-describedby": failed ? errId : undefined } as const;
  return (
    <div className={`${styles.more} ${styles.pick}`}>
      <div className={styles.row}>
        <label>
          {format("L_AI_MODEL")}
          <select {...common} aria-label={actName(name, "L_AI_MODEL")} value={model ?? ""} disabled={busy} onChange={(e) => void save(e.target.value || null, effort)}>
            <option value="">{format("L_AI_MODEL_DEFAULT")}</option>
            {models.map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
        </label>
        <label>
          {format("L_AI_EFFORT")}
          <select
            {...common}
            aria-label={actName(name, "L_AI_EFFORT")}
            value={effort ?? ""}
            disabled={busy || efforts.length === 0}
            onChange={(e) => void save(model, e.target.value as settings.Effort)}
          >
            {efforts.length === 0 && <option value="">{format("L_AI_EFFORT_UNSUPPORTED")}</option>}
            {efforts.map((v) => (
              <option key={v} value={v}>
                {format(`L_AI_EFFORT_${v.toUpperCase()}`)}
              </option>
            ))}
          </select>
        </label>
      </div>
      {failed && (
        <p id={errId} className={styles.err} role="alert">
          {formatError(failed)}
        </p>
      )}
    </div>
  );
}

/** 이 카드의 로그인 진행: 안내, 시작 응답 뒤 주소 `열기`·`복사`(백엔드가 허용 호스트 주소를 보냈을 때만)와 코드 칸. */
function LoginPanel({ name, errId, onError }: { name: string; errId?: string; onError: (e: AppError) => void }) {
  const { conn, step, url, codeInput, sending } = useLogin();
  const [copied, setCopied] = useState<string | null>(null);
  const open = () => {
    void settings.openLink(`login:${conn!}`).catch((e: unknown) => onError(asAppError(e, "settings_open_link", "settings")));
  };
  const copy = () => {
    navigator.clipboard.writeText(url!).then(
      () => setCopied("L_SUB_COPIED"),
      () => setCopied("L_SUB_COPY_FAILED"),
    );
  };
  const act = (key: string) => format("L_SUB_ACTION", { name, action: format(key) });
  return (
    <div className={`${styles.more} ${styles.panel}`}>
      <p>{format("L_SUB_LOGIN_WAIT")}</p>
      {step !== "starting" && codeInput && (
        <>
          <p>{format("L_SUB_NO_BROWSER")}</p>
          {url && (
            <div className={styles.row}>
              <button type="button" className={styles.btn} aria-label={act("L_SUB_OPEN")} onClick={open}>
                {format("L_SUB_OPEN")}
              </button>
              <button type="button" className={styles.btn} aria-label={act("L_SUB_COPY")} onClick={copy}>
                {format("L_SUB_COPY")}
              </button>
              <span aria-live="polite">{copied && format(copied)}</span>
            </div>
          )}
          <CodeForm sending={sending} errId={errId} />
        </>
      )}
    </div>
  );
}

/** 코드 원문은 이 입력 칸 state 에만. 넘기기에 성공하면 비우고, 실패하면 고쳐 다시 보낼 수 있게 남긴다. */
function CodeForm({ sending, errId }: { sending: boolean; errId?: string }) {
  const [code, setCode] = useState("");
  const id = useId();
  const send = async (e: FormEvent) => {
    e.preventDefault();
    if (await submitCode(code)) setCode("");
  };
  return (
    <form onSubmit={(e) => void send(e)}>
      <label htmlFor={id}>{format("L_SUB_CODE")}</label>
      <div className={styles.row}>
        <input
          id={id}
          className={styles.input}
          value={code}
          autoComplete="off"
          spellCheck={false}
          aria-describedby={errId}
          onChange={(e) => setCode(e.target.value)}
        />
        <button type="submit" className={styles.btn} disabled={sending || code.trim() === ""}>
          {format("L_SUB_CODE_SEND")}
        </button>
      </div>
    </form>
  );
}

type ConfirmProps = { id: "claude" | "codex"; name: string; ask: Ask; onClose: () => void; runStore: Ctx["runStore"] };

/** CLI 로그아웃·다른 계정으로 로그인은 이 컴퓨터의 CLI 로그인 자체를 바꾸므로 한 번 확인한다(F12). */
function Confirm({ id, name, ask, onClose, runStore }: ConfirmProps) {
  const action = format(ask === "logout" ? "L_SUB_LOGOUT" : "L_SUB_SWITCH");
  const ok = () => {
    onClose();
    if (ask === "logout") runStore(() => logout(id));
    else void start(id, true);
  };
  // 설정 창도 document 에서 Esc 를 받아 닫힌다. React 는 루트에서 먼저 받으므로 여기서 멈춰 확인창만 닫는다.
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    onClose();
  };
  return (
    <div onKeyDown={onKey}>
      <Modal title={format("L_SUB_ACTION", { name, action })} onClose={onClose} testId="subConfirm">
        <p>{format("L_SUB_CONFIRM", { cli: format(`L_SUB_CLI_${upper(id)}`) })}</p>
        <div className={`${styles.row} ${styles.end}`}>
          <button type="button" className={styles.btn} onClick={onClose}>
            {format("L_CANCEL")}
          </button>
          <button type="button" className={`${styles.btn} ${styles.pri}`} onClick={ok}>
            {action}
          </button>
        </div>
      </Modal>
    </div>
  );
}
