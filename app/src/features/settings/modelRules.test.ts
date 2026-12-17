import { describe, expect, it } from "vitest";
import type { settings } from "../../ipc";
import { effortsFor, fitEffort } from "./modelRules";

type Effort = settings.Effort;

describe("fitEffort (T18.3 낮춤, 백엔드 model_tests 사례)", () => {
  const cases: [Effort[], Effort | null, Effort | null][] = [
    [["low", "medium", "high", "xhigh"], "max", "xhigh"],
    [["low", "high"], "xhigh", "high"],
    [["medium"], "low", "medium"],
    [["low", "high"], "high", "high"],
    [["low", "medium", "high"], "xhigh", "high"],
    [["low", "medium", "high"], "max", "high"],
    [["high", "xhigh"], "low", "high"],
    [[], "max", null],
    [["low", "high"], null, "low"],
    [["low", "medium", "high"], null, "medium"],
    [["high", "xhigh"], null, "high"],
    [[], null, null],
  ];
  it.each(cases)("%j 에서 %s → %s", (levels, e, want) => {
    expect(fitEffort(levels, e)).toBe(want);
  });
});

describe("effortsFor", () => {
  const choice: settings.ModelChoice = {
    model: "a",
    cliDefault: false,
    effort: "high",
    models: ["a", "b"],
    efforts: ["low", "medium"],
    effortsByModel: { a: ["high", "xhigh"] },
  };
  it("모델 칸이 있으면 그 모델 강도", () => {
    expect(effortsFor(choice, "a")).toEqual(["high", "xhigh"]);
  });
  it("모델 칸이 없으면 공통 강도", () => {
    expect(effortsFor(choice, "b")).toEqual(["low", "medium"]);
  });
  it("model null 이면 공통 강도", () => {
    expect(effortsFor(choice, null)).toEqual(["low", "medium"]);
  });
});
