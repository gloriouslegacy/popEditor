import { call } from "./invoke";

export { AppError, asAppError, call, log, toAppError } from "./invoke";
export { assetUrl, type AssetArea } from "./assets";
export * as update from "./update";
export * as smoke from "./smoke";
export * as fonts from "./fonts";
export * as presets from "./presets";
export * as settings from "./settings";
export type { AiOverview } from "./settings";
export * as jobs from "./jobs";
export type { GenerateRequest, JobError, JobEvent, JobHandle, ProviderRef, Variant, VariantWarning } from "./jobs";
export * as assets from "./assets";
export type { Imported } from "./assets";
export * as templates from "./templates";
export type { TemplateItem } from "./templates";
export * as projects from "./projects";
export type { CreateRequest, ListItem, Opened, ProjectAttachment } from "./projects";
export * as skills from "./skills";
export type { ImportResult, SaveOutcome, SkillDoc, SkillInput, SkillRow } from "./skills";
export * as exporter from "./export";
export type { ExportDone, ExportFolder, ExportPrep, PrintImage } from "./export";

export const app = {
  version: (): Promise<string> => call<string>("app_version"),
  notices: (): Promise<string> => call<string>("app_notices"),
};
