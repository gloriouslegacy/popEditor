/** RFC3339(저장한 컴퓨터의 로컬 오프셋)의 날짜·분까지를 그대로 `YYYY-MM-DD HH:MM` 으로. */
export const formatDateTime = (rfc3339: string) => rfc3339.slice(0, 16).replace("T", " ");

/**
 * 화소 수의 한국어 만 단위(F12 `최대 4천만 픽셀`, 백엔드 error.rs `pixels_text` 와 같은 규칙):
 * 만으로 나눠떨어지고 1억 미만이면 `4천만`·`2천5백만`·`50만`, 아니면 숫자 그대로.
 */
export function pixelsText(n: number): string {
  const man = Math.floor(n / 10_000);
  if (n % 10_000 !== 0 || man === 0 || man >= 10_000) return String(n);
  const part = (d: number, unit: string) => (d === 0 ? "" : `${d}${unit}`);
  return `${part(Math.floor(man / 1000), "천")}${part(Math.floor(man / 100) % 10, "백")}${part(man % 100, "")}만`;
}
