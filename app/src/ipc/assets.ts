import { AppError } from "./invoke";

/** popasset 영역(design-format F3). project 는 `project/<프로젝트 id>`. */
export type AssetArea = "preset" | "fonts" | "builtin-fonts" | "tmp" | `project/${string}`;

const KEY = /^[0-9a-f]{64}\.(png|jpg|svg|ttf|otf)$/;
/** builtin-fonts 는 해시 키가 아니라 내장 파일 이름(`/`·`..` 없음). */
const BUILTIN_FILE = /^(?!.*\.\.)[A-Za-z0-9][A-Za-z0-9._-]{0,99}\.(otf|ttf)$/;

/**
 * 화면 표시용 자산 URL(design-format F4). Windows WebView2 는 `http://popasset.localhost/…`, 그 밖은 `popasset://localhost/…`.
 * 영역·키를 인코딩하지 않는다(convertFileSrc 는 `/` 를 %2F 로 바꿔 404). 키 형식 밖이면 E_FORMAT 으로 던진다.
 */
export function assetUrl(area: AssetArea, key: string): string {
  if (!(area === "builtin-fonts" ? BUILTIN_FILE : KEY).test(key)) throw new AppError("E_FORMAT", "assetUrl E_FORMAT", { field: "key", example: "sha256.png" });
  const base = navigator.userAgent.includes("Windows") ? "http://popasset.localhost" : "popasset://localhost";
  return `${base}/${area}/${key}`;
}
