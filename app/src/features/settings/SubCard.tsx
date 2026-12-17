import { useId, useState, type FormEvent } from "react";
import { asAppError, settings, type AppError } from "../../ipc";
import { Icon } from "../../ui/Icon";
import { Modal } from "../../ui/Modal";
import { format, formatError } from "../../ui/messages";
import { useMenuButton } from "../../ui/useMenuButton";
import { clearError, getAiState, logout, recheck, setEnabled } from "./aiStore";
import { connName, subStateKey } from "./connText";
import { cancel, start, submitCode, useLogin } from "./loginStore";
import { ModelPick } from "./ModelPick";
import { subActions, type SubAct, type SubBtn } from "./subActions";
import styles from "./SubCard.module.css";
import { ProviderLogo } from "./usage/ProviderLogo";

type SubId = settings.SubId;
type State = NonNullable<settings.ConnRow["state"]>;
type Ask = "switch" | "logout";
type Ctx = { toggleGuide: () => void; ask: (a: Ask) => void; runStore: (req: () => Promise<boolean>) => void };

const upper = (id: string) => id.toUpperCase();
/** 백엔드가 카드 문구 키(params.card)를 실어 보낸 실패는 그 문구로, 나머지는 `코드: 문구`. */
export const cardText = (e: AppError) => (e.params.card ? `${e.code}: ${format(e.params.card)}` : formatError(e));

/** subActions 동작 → 요청. agy 에는 subActions 가 로그인 동작을 주지 않는다(id 검사는 타입 좁히기용). */
function run(id: SubId, act: SubAct, c: Ctx): void {
  if (act === "install") return c.toggleGuide();
  if (act === "recheck") return void recheck();
  if (act === "enable" || act === "disable") return c.runStore(() => setEnabled(id, act === "enable"));
  if (act === "cancel") return void cancel();
  if (act === "checking" || id === "agy") return;
  if (act === "login" || act === "retry") return void start(id, false);
  c.ask(act);
}

type Props = { id: SubId; conn: settings.ConnRow; busy: boolean };

/** 구독 연결 한 줄(F21): 로고·이름·상태·주 버튼·`⋯` 메뉴(배정은 subActions), 아래 줄 모델·강도. 이 카드의 로그인이 도는 동안만 `로그인하는 중…`(파랑). */
export function SubCard({ id, conn, busy }: Props) {
  const login = useLogin();
  const [guide, setGuide] = useState(false);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [local, setLocal] = useState<AppError | null>(null);
  const errId = `${useId()}-err`;
  const name = connName(id);
  const active = login.conn === id;
  const saved: State = conn.state ?? "checking";
  const state: State = active ? "loggingIn" : saved;
  const lamp = active ? "blue" : (conn.lamp ?? "gray");
  const error = login.failed?.conn === id ? login.failed.error : local;
  // aiStore 요청(쓰지 않음·로그아웃)의 실패는 절 위가 아니라 이 카드에 보인다.
  const runStore = async (req: () => Promise<boolean>) => {
    setLocal(null);
    if (await req()) return;
    setLocal(getAiState().error);
    clearError();
  };
  const ctx: Ctx = { toggleGuide: () => setGuide((g) => !g), ask: setAsk, runStore: (req) => void runStore(req) };
  const { main, menu } = subActions({
    id,
    state: saved,
    login: active ? "this" : login.conn ? "other" : "none",
    failed: login.failed?.conn === id,
    starting: login.step === "starting",
    busy,
  });
  return (
    <li className={styles.card} data-testid={`sub_${id}`}>
      <ProviderLogo provider={id} />
      <div className={styles.name}>
        <b>{name}</b>
        <small>{format(`L_SUB_CLI_${upper(id)}`)}</small>
      </div>
      <span className={`${styles.st} ${styles[lamp]}`} data-testid={`state_${id}`} aria-live="polite">
        <i className={styles.dot} aria-hidden="true" />
        {format(subStateKey(state))}
      </span>
      {main ? (
        <button
          type="button"
          className={styles.btn}
          data-testid={`main_${id}`}
          aria-label={format("L_SUB_ACTION", { name, action: format(main.key) })}
          aria-expanded={main.act === "install" ? guide : undefined}
          disabled={main.off}
          onClick={() => run(id, main.act, ctx)}
        >
          {format(main.key)}
        </button>
      ) : (
        <span />
      )}
      {menu.length > 0 ? <SubMenu label={format("L_ITEM_MORE", { name })} items={menu} busy={busy} onPick={(a) => run(id, a, ctx)} /> : <span />}
      {state === "notInstalled" && guide && <Guide keys={[`L_AI_GUIDE_INSTALL_${upper(id)}`, `L_AI_GUIDE_INSTALL_HELP_${upper(id)}`]} />}
      {state === "loginNeeded" && id === "agy" && <Guide keys={["L_AI_GUIDE_LOGIN_AGY"]} />}
      {active && <LoginPanel name={name} errId={error ? errId : undefined} onError={setLocal} />}
      {conn.direct && !active && <ModelPick conn={conn} busy={busy} listFailed={false} />}
      {error && (
        <p id={errId} className={`${styles.more} ${styles.err}`} role="alert">
          {cardText(error)}
        </p>
      )}
      {ask && id !== "agy" && <Confirm id={id} name={name} ask={ask} onClose={() => setAsk(null)} runStore={ctx.runStore} />}
    </li>
  );
}

const Guide = ({ keys }: { keys: string[] }) => (
  <div className={`${styles.more} ${styles.panel}`}>
    {keys.map((k) => (
      <p key={k}>{format(k)}</p>
    ))}
  </div>
);

/** `⋯` 메뉴(동작은 `useMenuButton`). 꺼진 항목도 ↑↓ 로 지나가도록 `disabled` 대신 `aria-disabled` 로 두고 누르면 아무 일 없다. */
function SubMenu({ label, items, busy, onPick }: { label: string; items: SubBtn[]; busy: boolean; onPick: (a: SubAct) => void }) {
  const m = useMenuButton(busy);
  return (
    <div {...m.wrapProps}>
      <button {...m.buttonProps} className={`${styles.btn} ${styles.icon}`} aria-label={label}>
        <Icon name="dots" />
      </button>
      {m.open && (
        <ul {...m.menuProps} aria-label={label}>
          {items.map((b) => (
            <li key={b.act} role="none">
              <button type="button" role="menuitem" className={styles.item} aria-disabled={b.off} onClick={b.off ? undefined : m.pick(() => onPick(b.act))}>
                {format(b.key)}
              </button>
            </li>
          ))}
        </ul>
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
  return (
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
  );
}
