import { call } from "./invoke";

export { AppError, call } from "./invoke";
export * as update from "./update";
export * as smoke from "./smoke";
export * as fonts from "./fonts";

export const app = {
  version: (): Promise<string> => call<string>("app_version"),
};
