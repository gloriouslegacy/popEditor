import { describe, expect, it } from "vitest";
import ko from "../../../shared/messages.ko.json";
import type { settings } from "../../ipc";
import { subActions, type SubAct, type SubInput } from "./subActions";

type State = SubInput["state"];
const base: SubInput = { id: "claude", state: "connected", login: "none", failed: false, starting: false, busy: false };
const run = (p: Partial<SubInput>) => subActions({ ...base, ...p });
const acts = (p: Partial<SubInput>) => {
  const r = run(p);
  return [r.main?.act ?? null, r.menu.map((b) => b.act)];
};

// F21 구독 카드 표(T21.14): 상태 9종 → 주 버튼·⋯ 항목.
const TABLE: [State, SubAct | null, SubAct[]][] = [
  ["connected", "logout", ["switch", "recheck", "disable"]],
  ["loginNeeded", "login", ["recheck", "disable"]],
  ["notInstalled", "install", ["recheck", "disable"]],
  ["loggingIn", null, []],
  ["notSubscription", "switch", ["logout", "recheck", "disable"]],
  ["freeBlocked", "switch", ["logout", "recheck", "disable"]],
  ["checkFailed", "recheck", ["disable"]],
  ["checking", "checking", ["disable"]],
  ["disabled", "enable", []],
];
const STATES = TABLE.map(([s]) => s);
const LOCKED_BY_LOGIN: SubAct[] = ["login", "retry", "logout", "switch"];

describe("subActions (T21.14 규칙 표)", () => {
  it.each(TABLE)("%s → 주 %s · ⋯ %j", (state, main, menu) => {
    expect(acts({ state })).toEqual([main, menu]);
  });

  it("로그인 실패 뒤 로그인 필요 → 주 버튼 다시 시도", () => {
    expect(acts({ state: "loginNeeded", failed: true })).toEqual(["retry", ["recheck", "disable"]]);
    expect(acts({ state: "connected", failed: true })).toEqual(["logout", ["switch", "recheck", "disable"]]);
  });

  it.each(STATES)("%s · 이 카드 로그인 중 → 주 로그인 취소만, 시작 응답 전엔 꺼짐", (state) => {
    expect(run({ state, login: "this" })).toEqual({ main: { act: "cancel", key: "L_SUB_LOGIN_CANCEL", off: false }, menu: [] });
    expect(run({ state, login: "this", starting: true }).main?.off).toBe(true);
    expect(run({ state, login: "this", busy: true }).main?.off).toBe(false);
  });

  it.each(STATES)("%s · 다른 카드 로그인 중 → 같은 항목, 로그인·로그아웃·다른 계정만 꺼짐", (state) => {
    const r = run({ state, login: "other" });
    expect([r.main?.act ?? null, r.menu.map((b) => b.act)]).toEqual(acts({ state }));
    for (const b of [r.main, ...r.menu].filter((b) => b !== null)) {
      expect(b.off).toBe(b.act === "checking" || LOCKED_BY_LOGIN.includes(b.act));
    }
  });

  it.each(STATES)("%s · 저장 중 → 설치 안내 말고 모두 꺼짐", (state) => {
    for (const login of ["none", "other"] as const) {
      const r = run({ state, login, busy: true });
      for (const b of [r.main, ...r.menu].filter((b) => b !== null)) expect(b.off).toBe(b.act !== "install");
    }
  });

  it.each(STATES)("%s · 아무것도 안 돌면 확인 중… 말고 모두 켜짐", (state) => {
    const r = run({ state });
    for (const b of [r.main, ...r.menu].filter((b) => b !== null)) expect(b.off).toBe(b.act === "checking");
  });

  it("백엔드가 로그인 중이라 해도 이 앱 로그인이 아니면 취소 없음", () => {
    expect(run({ state: "loggingIn", login: "other" })).toEqual({ main: null, menu: [] });
  });

  const AGY: [State, SubAct | null, SubAct[]][] = [
    ["connected", null, ["recheck", "disable"]],
    ["loginNeeded", null, ["recheck", "disable"]],
    ["notSubscription", null, ["recheck", "disable"]],
    ["freeBlocked", null, ["recheck", "disable"]],
    ["notInstalled", "install", ["recheck", "disable"]],
    ["checkFailed", "recheck", ["disable"]],
    ["checking", "checking", ["disable"]],
    ["disabled", "enable", []],
    ["loggingIn", null, []],
  ];
  it.each(AGY)("agy %s → 로그인·로그아웃·다른 계정 없음: 주 %s · ⋯ %j", (state, main, menu) => {
    expect(acts({ id: "agy", state })).toEqual([main, menu]);
    expect(acts({ id: "agy", state, failed: true })).toEqual([main, menu]);
  });

  it.each(["claude", "codex"] as settings.SubId[])("%s 는 같은 표", (id) => {
    for (const [state, main, menu] of TABLE) expect(acts({ id, state })).toEqual([main, menu]);
  });

  it("문구 키는 카탈로그에 있음", () => {
    const keys = STATES.flatMap((state) => {
      const r = run({ state, failed: true });
      return [r.main, ...r.menu].filter((b) => b !== null).map((b) => b.key);
    });
    keys.push(run({ login: "this" }).main!.key, run({ state: "loginNeeded" }).main!.key);
    expect(new Set(keys).size).toBe(10);
    for (const k of keys) expect(ko).toHaveProperty(k);
  });
});
