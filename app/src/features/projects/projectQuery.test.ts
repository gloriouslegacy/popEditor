import { describe, expect, it } from "vitest";
import type { ProjectMeta } from "../../domain";
import type { ListItem } from "../../ipc";
import { filter, sortItems } from "./projectQuery";

const item = (id: string, name: string, updatedAt = "2026-12-04T09:42:10+09:00"): ListItem => ({
  id,
  meta: { v: 1, id, name, updatedAt, createdAt: updatedAt } as ProjectMeta,
});
const broken: ListItem = { id: "broken", meta: null };
const ids = (items: ListItem[]) => items.map((it) => it.id);

const LATTE = item("latte", "봄 라떼", "2026-12-05T10:00:00+09:00");
const FALL = item("fall", "가을 세일", "2026-12-04T10:00:00+09:00");
const SPRING = item("spring", "봄 세일", "2026-12-03T10:00:00+09:00");
const LIST = [LATTE, FALL, SPRING, broken];

describe("T25.1 filter", () => {
  it("이름에 검색어가 든 것만 남기고 손상은 뺀다", () => {
    expect(ids(filter(LIST, "세일"))).toEqual(["fall", "spring"]);
    expect(filter(LIST, "없는말")).toEqual([]);
  });

  it("대소문자를 무시한다", () => {
    const list = [item("a", "Spring SALE"), item("b", "winter")];
    expect(ids(filter(list, "sale"))).toEqual(["a"]);
    expect(ids(filter(list, "WINTER"))).toEqual(["b"]);
  });

  it("앞뒤 공백을 무시한다", () => {
    expect(ids(filter(LIST, "  봄 "))).toEqual(["latte", "spring"]);
  });

  it("빈 칸·공백만이면 손상까지 전체를 받은 순서 그대로", () => {
    expect(ids(filter(LIST, ""))).toEqual(ids(LIST));
    expect(ids(filter(LIST, "   "))).toEqual(ids(LIST));
  });
});

describe("T25.2 sortItems", () => {
  it("최근 수정 순은 받은 순서, 손상은 맨 뒤", () => {
    expect(ids(sortItems([broken, LATTE, FALL], "recent", "ko"))).toEqual(["latte", "fall", "broken"]);
  });

  it("이름 순은 한국어 Collator 순, 손상은 맨 뒤", () => {
    expect(ids(sortItems(LIST, "name", "ko"))).toEqual(["fall", "latte", "spring", "broken"]);
  });

  it("이름 순은 화면 언어 Collator 를 따른다", () => {
    const list = [item("b", "banana"), item("c", "Cherry"), item("a", "apple")];
    expect(ids(sortItems(list, "name", "en"))).toEqual(["a", "b", "c"]);
  });

  it("같은 이름은 최근 수정 순(시간대가 달라도 시각으로 비교)", () => {
    const older = item("older", "봄 세일", "2026-12-04T09:00:00+09:00");
    const newer = item("newer", "봄 세일", "2026-12-04T01:00:00+00:00");
    expect(ids(sortItems([older, newer], "name", "ko"))).toEqual(["newer", "older"]);
  });

  it("받은 배열을 바꾸지 않는다", () => {
    const list = [SPRING, FALL];
    sortItems(list, "name", "ko");
    expect(ids(list)).toEqual(["spring", "fall"]);
  });
});
