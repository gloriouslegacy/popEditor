import { format, getLanguage } from "./messages";

const LOCALE = { ko: "ko-KR", en: "en-US" } as const;
const locale = () => LOCALE[getLanguage()];

/** ko 오전·오후는 ICU 판본마다 `AM`·`PM` 으로 나오기도 해서(ICU 78 실측) 시각(hour)으로 직접 채운다. */
function dateText(date: Date | number, hour: number, options: Intl.DateTimeFormatOptions): string {
  const parts = new Intl.DateTimeFormat(locale(), { ...options, hour: "numeric", minute: "2-digit" }).formatToParts(date);
  const ko = getLanguage() === "ko";
  return parts.map((p) => (ko && p.type === "dayPeriod" ? format(hour < 12 ? "L_FMT_AM" : "L_FMT_PM") : p.value)).join("");
}

/**
 * RFC3339(저장한 컴퓨터의 로컬 오프셋)의 날짜·분까지를 화면 언어로(F14): ko `2026. 12. 15. 오후 3:04`·en `Dec 15, 2026, 3:04 PM`.
 * 저장 시각 그대로 보이도록 오프셋은 버리고 구성값을 UTC 로 조립해 UTC 로 표기한다(시간대 변환 없음).
 * 형식이 깨진 값은 목록 화면이 터지지 않도록 원문 앞 16자를 그대로 보인다.
 */
export function formatDateTime(rfc3339: string): string {
  const [y, mo, d, h, mi] = rfc3339.slice(0, 16).split(/[-T:]/).map(Number);
  const utc = Date.UTC(y, mo - 1, d, h, mi);
  if (Number.isNaN(utc)) return rfc3339.slice(0, 16).replace("T", " ");
  const month = getLanguage() === "ko" ? "numeric" : "short";
  return dateText(utc, h, { year: "numeric", month, day: "numeric", timeZone: "UTC" });
}

/** 이 컴퓨터 시각의 시:분을 화면 언어로(F14): ko `오후 3:04`·en `3:04 PM`. */
export const formatTime = (date: Date) => dateText(date, date.getHours(), {});

/** 읽기용 개수·크기의 천 단위 쉼표(F14). 해상도·좌표·입력값·퍼센트·오류 한계 숫자에는 쓰지 않는다. */
export const formatCount = (n: number) => new Intl.NumberFormat(locale()).format(n);

/**
 * 화소 수 표기(F14). en 은 쉼표(`40,000,000`). ko 는 만 단위(F12 `최대 4천만 픽셀`):
 * 만으로 나눠떨어지고 1억 미만이면 `4천만`·`2천5백만`·`50만`, 아니면 숫자 그대로.
 */
export function pixelsText(n: number): string {
  if (getLanguage() === "en") return formatCount(n);
  const man = Math.floor(n / 10_000);
  if (n % 10_000 !== 0 || man === 0 || man >= 10_000) return String(n);
  const part = (d: number, unit: string) => (d === 0 ? "" : `${d}${unit}`);
  const thousands = part(Math.floor(man / 1000), format("L_FMT_THOUSAND"));
  const hundreds = part(Math.floor(man / 100) % 10, format("L_FMT_HUNDRED"));
  return `${thousands}${hundreds}${part(man % 100, "")}${format("L_FMT_TEN_THOUSAND")}`;
}
