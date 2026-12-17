import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import type { OutputFormat } from "../../domain";
import { format } from "../../ui/messages";
import { activeFormats, draftOf, fieldError, pdfMinDpi, type NumField } from "./exportRules";
import { FormatPicker } from "./FormatPicker";
import { OutputFields } from "./OutputFields";
import { WarnConfirm } from "./WarnConfirm";

function Fields({ jpgOn = true }: { jpgOn?: boolean }) {
  const [v, setV] = useState({ dpi: "150", jpgQuality: "90" });
  const onChange = (f: NumField, text: string) => setV((s) => ({ ...s, [f]: text }));
  return <OutputFields dpi={v.dpi} jpgQuality={v.jpgQuality} jpgOn={jpgOn} pdfMm={null} onChange={onChange} />;
}

const rangeText = (label: string, min: number, max: number) => format("E_RANGE", { field: label, min, max });

describe("exportRules", () => {
  it("T9.6 PDF 최소 DPI 는 core preset_warnings 와 같은 값(같은 입력)", () => {
    expect(pdfMinDpi(14400, 1920, 72)).toBeNull();
    expect(pdfMinDpi(14401, 1920, 72)).toBe(73);
    expect(pdfMinDpi(1080, 16384, 72)).toBe(82);
    expect(pdfMinDpi(1080, 16384, 82)).toBeNull();
  });

  it("막힌 PDF·.ai 만 빼고 나머지 형식은 내보냄", () => {
    expect(activeFormats(["png", "pdf", "ai"], 73)).toEqual(["png"]);
    expect(activeFormats(["png", "pdf"], null)).toEqual(["png", "pdf"]);
  });

  it("첫 값은 프리셋 기본값, 빈 칸은 E_REQUIRED·숫자 아님은 E_RANGE", () => {
    expect(draftOf({ formats: ["jpg"], dpi: 300, jpgQuality: 90 })).toEqual({ formats: ["jpg"], dpi: "300", jpgQuality: "90" });
    expect(fieldError("dpi", " ")?.code).toBe("E_REQUIRED");
    expect(fieldError("dpi", "7.5")?.code).toBe("E_RANGE");
  });
});

describe("OutputFields", () => {
  it.each([
    ["dpi", "L_FIELD_DPI", 72, 600],
    ["jpgQuality", "L_FIELD_JPG_QUALITY", 50, 100],
  ] as const)("T9.6 %s 경계값에서 입력 즉시 E_RANGE", async (field, label, min, max) => {
    const user = userEvent.setup();
    render(<Fields />);
    const input = screen.getByTestId(field);
    const msg = screen.getByTestId(`${field}-msg`);
    for (const [n, bad] of [
      [min - 1, true],
      [min, false],
      [max, false],
      [max + 1, true],
    ] as const) {
      await user.clear(input);
      await user.type(input, String(n));
      expect(input).toHaveValue(String(n));
      expect(input.getAttribute("aria-invalid")).toBe(String(bad));
      if (bad) expect(msg.textContent).toContain(rangeText(label, min, max));
      else expect(msg.textContent).not.toContain(rangeText(label, min, max));
    }
  });

  it("T9.6 JPG 를 안 고르면 품질 칸이 꺼지고 안내", () => {
    render(<Fields jpgOn={false} />);
    expect(screen.getByTestId("jpgQuality")).toBeDisabled();
    expect(screen.getByTestId("jpgQuality-msg")).toHaveTextContent(format("I_EXPORT_JPG_ONLY"));
    expect(screen.getByTestId("dpi")).toBeEnabled();
  });
});

describe("FormatPicker", () => {
  it("T9.6 페이지가 너무 크면 PDF·.ai 만 끄고 최소 DPI 사유 한 줄", () => {
    render(<FormatPicker value={["png", "pdf"]} minDpi={82} onChange={vi.fn()} />);
    expect(screen.getByTestId("fmt-pdf")).toBeDisabled();
    expect(screen.getByTestId("fmt-ai")).toBeDisabled();
    expect(screen.getByTestId("fmt-png")).toBeEnabled();
    expect(screen.getByTestId("fmtBlocked")).toHaveTextContent(format("W_PDF_PAGE_TOO_LARGE", { dpi: 82 }));
    const pdf = screen.getByRole("checkbox", { name: format("L_OUT_PDF") });
    expect(pdf).toHaveAccessibleDescription(expect.stringContaining(format("W_PDF_PAGE_TOO_LARGE", { dpi: 82 })));
    expect(screen.getByRole("checkbox", { name: format("L_OUT_PNG") })).toHaveAccessibleDescription(format("I_EXPORT_FMT_PNG"));
  });

  it("고르면 형식 순서대로 onChange, 하나도 없으면 안내", async () => {
    const onChange = vi.fn<(f: OutputFormat[]) => void>();
    const { rerender } = render(<FormatPicker value={["pdf"]} minDpi={null} onChange={onChange} />);
    expect(screen.queryByTestId("fmtBlocked")).toBeNull();
    await userEvent.click(screen.getByTestId("fmt-png"));
    expect(onChange).toHaveBeenLastCalledWith(["png", "pdf"]);
    rerender(<FormatPicker value={[]} minDpi={null} onChange={onChange} />);
    expect(screen.getByTestId("fmtNone")).toHaveTextContent(format("I_EXPORT_FORMAT_NONE"));
  });
});

describe("WarnConfirm", () => {
  const setup = () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(<WarnConfirm warnings={[{ code: "W_SVG_TEXT_FONT" }]} onConfirm={onConfirm} onCancel={onCancel} />);
    return { onConfirm, onCancel };
  };

  it("경고 목록을 보이고 계속을 눌러야 onConfirm", async () => {
    const { onConfirm, onCancel } = setup();
    expect(screen.getByTestId("warnList")).toHaveTextContent(format("W_SVG_TEXT_FONT"));
    await userEvent.click(screen.getByRole("button", { name: format("L_EXPORT_WARN_GO") }));
    expect(onConfirm).toHaveBeenCalledOnce();
    expect(onCancel).not.toHaveBeenCalled();
  });

  it("취소·Esc 는 onCancel, onConfirm 없음", async () => {
    const { onConfirm, onCancel } = setup();
    expect(screen.getByRole("button", { name: format("L_CANCEL") })).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: format("L_CANCEL") }));
    await userEvent.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledTimes(2);
    expect(onConfirm).not.toHaveBeenCalled();
  });
});
