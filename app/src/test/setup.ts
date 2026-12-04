import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// globals 를 켜지 않아 Testing Library 자동 정리가 돌지 않으므로 직접 등록한다.
afterEach(cleanup);
