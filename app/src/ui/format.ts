/** RFC3339(저장한 컴퓨터의 로컬 오프셋)의 날짜·분까지를 그대로 `YYYY-MM-DD HH:MM` 으로. */
export const formatDateTime = (rfc3339: string) => rfc3339.slice(0, 16).replace("T", " ");
