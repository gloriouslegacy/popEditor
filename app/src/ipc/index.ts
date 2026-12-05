import { call } from "./invoke";

export { AppError, call, log, toAppError } from "./invoke";
export { assetUrl, type AssetArea } from "./assets";
export * as update from "./update";
export * as smoke from "./smoke";
export * as fonts from "./fonts";
export * as presets from "./presets";
export * as settings from "./settings";
export type { AiOverview, AuthMode, ProviderRowDto } from "./settings";

export const app = {
  version: (): Promise<string> => call<string>("app_version"),
};
