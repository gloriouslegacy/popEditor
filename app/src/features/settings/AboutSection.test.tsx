import { expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { app } from "../../ipc";
import { setLanguage } from "../../ui/messages";
import { AboutSection } from "./AboutSection";

vi.mock("../../ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../ipc")>()),
  app: { version: vi.fn() },
}));

it("버전 글이 보인 뒤 화면 언어를 en 으로 바꾸면 en 으로 다시 그린다(F14 T14.3)", async () => {
  vi.mocked(app.version).mockResolvedValue("0.0.1");
  const { rerender } = render(<AboutSection onUpdateFound={vi.fn()} />);
  expect(await screen.findByText("버전 0.0.1")).toBeInTheDocument();
  act(() => setLanguage("en"));
  rerender(<AboutSection onUpdateFound={vi.fn()} />);
  expect(screen.getByText("Version 0.0.1")).toBeInTheDocument();
});
