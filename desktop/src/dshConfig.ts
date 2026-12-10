import type {
  DshAppliedConfig,
  DshConfig,
  DshInputModality,
  DshModelConfig,
  DshProfileState,
  DshState,
  ModelDetails,
} from "./ipc";

/**
 * dsh form rules mirrored from
 * `desktop/src-tauri/src/manager_core/agent/dsh/constants.rs`.
 *
 * The Rust side stays authoritative: these checks only keep the desktop from
 * sending requests the manager is bound to reject, and they never relax a rule.
 */

/** Profiles selectable for one managed route (frozen 16-file token cap). */
export const DSH_MAX_SELECTED_PROFILES = 11;
export const DSH_MAX_PROFILE_NAME_BYTES = 64;
export const DSH_MAX_ROUTE_KEY_BYTES = 64;
export const DSH_MAX_REF_BYTES = 64;
export const DSH_MAX_MODEL_ID_BYTES = 256;
export const DSH_MAX_MODEL_NAME_BYTES = 128;
export const DSH_MAX_MODELS = 1000;
export const DSH_MAX_TOKENS = 2 ** 40;

/** `supportedProtocols()` of the installed `@deepseek-ai/dsh-llm-pi-ai`. */
export const DSH_SUPPORTED_PROTOCOLS = [
  "openai-completions",
  "openai-responses",
  "anthropic-messages",
  "google-generative-ai",
] as const;

export type DshProtocol = (typeof DSH_SUPPORTED_PROTOCOLS)[number];

/** `MODALITIES` of the installed build. */
export const DSH_SUPPORTED_MODALITIES = ["text", "image"] as const;

/** Built-in pi-ai catalog provider ids a route key must never collide with. */
export const DSH_CATALOG_PROVIDER_IDS: readonly string[] = [
  "amazon-bedrock",
  "ant-ling",
  "anthropic",
  "azure",
  "baseten",
  "cerebras",
  "cloudflare-ai-gateway",
  "cloudflare-workers-ai",
  "deepseek",
  "fireworks",
  "github-copilot",
  "google",
  "google-vertex",
  "groq",
  "huggingface",
  "kimi-coding",
  "meta",
  "minimax",
  "minimax-cn",
  "mistral",
  "moonshotai",
  "moonshotai-cn",
  "nvidia",
  "openai",
  "openai-codex",
  "opencode",
  "opencode-go",
  "openrouter",
  "qwen-token-plan",
  "qwen-token-plan-cn",
  "qwen-token-plan-individual",
  "qwen-token-plan-individual-cn",
  "radius",
  "together",
  "typesafe",
  "vercel-ai-gateway",
  "xai",
  "xiaomi",
  "xiaomi-token-plan-ams",
  "xiaomi-token-plan-cn",
  "xiaomi-token-plan-sgp",
  "zai",
  "zai-coding-cn",
];

export const DSH_DEFAULT_PROFILE = "desktop";
export const DSH_DEFAULT_ROUTE_KEY = "codeasier-router";
export const DSH_DEFAULT_REF = "CODEASIER_ROUTER_API_KEY";

const ROUTE_KEY_BODY = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
const REF = /^[A-Za-z_][A-Za-z0-9_]*$/;
const PROFILE_FORBIDDEN = /[\\/:*?"<>|]/;

function byteLength(value: string): number {
  return new TextEncoder().encode(value).length;
}

function hasControlCharacter(value: string): boolean {
  for (const character of value) {
    const code = character.codePointAt(0) ?? 0;
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

export function isDshSupportedProtocol(value: string): value is DshProtocol {
  return (DSH_SUPPORTED_PROTOCOLS as readonly string[]).includes(value);
}

export function isDshSupportedModality(
  value: string,
): value is DshInputModality {
  return (DSH_SUPPORTED_MODALITIES as readonly string[]).includes(value);
}

export function isDshCatalogProviderId(value: string): boolean {
  return DSH_CATALOG_PROVIDER_IDS.includes(value);
}

export function isValidDshRouteKey(value: string): boolean {
  return (
    value.length > 0 &&
    byteLength(value) <= DSH_MAX_ROUTE_KEY_BYTES &&
    ROUTE_KEY_BODY.test(value)
  );
}

export function isValidDshRef(value: string): boolean {
  return (
    value.length > 0 &&
    byteLength(value) <= DSH_MAX_REF_BYTES &&
    REF.test(value)
  );
}

export function isValidDshProfileName(value: string): boolean {
  if (
    value.length === 0 ||
    byteLength(value) > DSH_MAX_PROFILE_NAME_BYTES ||
    value === "." ||
    value === ".." ||
    value === "node_modules"
  ) {
    return false;
  }
  return !hasControlCharacter(value) && !PROFILE_FORBIDDEN.test(value);
}

function isValidModelId(value: string): boolean {
  if (
    value.length === 0 ||
    byteLength(value) > DSH_MAX_MODEL_ID_BYTES ||
    hasControlCharacter(value)
  ) {
    return false;
  }
  return value.trim() === value;
}

function isValidModelName(value: string): boolean {
  return (
    value.length > 0 &&
    byteLength(value) <= DSH_MAX_MODEL_NAME_BYTES &&
    !hasControlCharacter(value)
  );
}

function isPositiveToken(value: number): boolean {
  return Number.isSafeInteger(value) && value > 0 && value <= DSH_MAX_TOKENS;
}

/** Validation failures, keyed so the UI can localize them. */
export type DshValidationError =
  | "profiles.required"
  | "profiles.tooMany"
  | "profiles.duplicate"
  | "profiles.unknown"
  | "profiles.invalid"
  | "profiles.unwritable"
  | "ref.required"
  | "ref.invalid"
  | "models.required"
  | "models.tooMany"
  | "models.duplicateId"
  | "models.invalidId"
  | "models.invalidName"
  | "models.contextWindow"
  | "models.maxTokens"
  | "models.input"
  | "homePatch.override";

export function validateDshConfig(
  config: DshConfig,
  state: DshState | undefined,
): DshValidationError[] {
  const errors: DshValidationError[] = [];
  const profiles = state?.profiles ?? [];
  const known = new Map(profiles.map((profile) => [profile.name, profile]));

  if (state?.home_patch_overrides) errors.push("homePatch.override");

  if (config.profiles.length === 0) {
    errors.push("profiles.required");
  } else {
    if (config.profiles.length > DSH_MAX_SELECTED_PROFILES) {
      errors.push("profiles.tooMany");
    }
    const seen = new Set<string>();
    for (const name of config.profiles) {
      if (seen.has(name)) {
        errors.push("profiles.duplicate");
        continue;
      }
      seen.add(name);
      if (!isValidDshProfileName(name)) {
        errors.push("profiles.invalid");
        continue;
      }
      const profile = known.get(name);
      if (!profile) {
        errors.push("profiles.unknown");
        continue;
      }
      if (profile.invalid || !profile.writable)
        errors.push("profiles.unwritable");
    }
  }

  if (config.api_key_env.length === 0) errors.push("ref.required");
  else if (!isValidDshRef(config.api_key_env)) errors.push("ref.invalid");

  if (config.models.length === 0) {
    errors.push("models.required");
  } else {
    if (config.models.length > DSH_MAX_MODELS) errors.push("models.tooMany");
    const ids = new Set<string>();
    for (const model of config.models) {
      if (ids.has(model.id)) {
        errors.push("models.duplicateId");
        continue;
      }
      ids.add(model.id);
      if (!isValidModelId(model.id)) errors.push("models.invalidId");
      if (model.name !== undefined && !isValidModelName(model.name)) {
        errors.push("models.invalidName");
      }
      if (!isPositiveToken(model.context_window))
        errors.push("models.contextWindow");
      if (!isPositiveToken(model.max_tokens)) errors.push("models.maxTokens");
      if (model.input.length === 0) {
        errors.push("models.input");
      } else {
        const modalities = new Set<string>();
        for (const modality of model.input) {
          if (!isDshSupportedModality(modality) || modalities.has(modality)) {
            errors.push("models.input");
            break;
          }
          modalities.add(modality);
        }
      }
    }
  }

  return [...new Set(errors)];
}

export function isDshConfigValid(
  config: DshConfig,
  state: DshState | undefined,
): boolean {
  return validateDshConfig(config, state).length === 0;
}

/** Profiles a managed route may be written into. */
export function selectableDshProfiles(
  state: DshState | undefined,
): DshProfileState[] {
  if (!state || state.home_patch_overrides) return [];
  return (state.profiles ?? []).filter(
    (profile) => !profile.invalid && profile.writable,
  );
}

/**
 * Capability detail mapped onto the fields dsh requires. `null` means the
 * catalog could not tell us, which the UI must surface as unknown rather than
 * silently defaulting.
 */
export interface DshModelDerivation {
  context_window: number | null;
  max_tokens: number | null;
  input: DshInputModality[];
}

export function deriveDshModel(
  details: ModelDetails | undefined,
): DshModelDerivation {
  const context = details?.context_window ?? details?.context_length ?? null;
  const output = details?.max_output ?? details?.max_completion_tokens ?? null;
  return {
    context_window:
      context !== null && isPositiveToken(context) ? context : null,
    max_tokens: output !== null && isPositiveToken(output) ? output : null,
    input: details?.vision === true ? ["text", "image"] : ["text"],
  };
}

export interface DshModelDraft {
  id: string;
  name: string;
  context_window: string;
  max_tokens: string;
  input: DshInputModality[];
  /** Fields the user edited; a catalog refresh must never revert them. */
  overridden: {
    context_window: boolean;
    max_tokens: boolean;
    input: boolean;
    name: boolean;
  };
}

export function emptyDshModelDraft(id: string): DshModelDraft {
  return {
    id,
    name: "",
    context_window: "",
    max_tokens: "",
    input: ["text"],
    overridden: {
      context_window: false,
      max_tokens: false,
      input: false,
      name: false,
    },
  };
}

function parseToken(value: string): number | null {
  if (!/^\d+$/.test(value)) return null;
  const parsed = Number(value);
  return isPositiveToken(parsed) ? parsed : null;
}

/**
 * Re-derive a draft from refreshed catalog details without touching fields the
 * user overrode. Returns the same reference when nothing changed so callers can
 * skip a state update.
 */
export function refreshDshModelDraft(
  draft: DshModelDraft,
  details: ModelDetails | undefined,
): DshModelDraft {
  const derived = deriveDshModel(details);
  const next: DshModelDraft = { ...draft, overridden: { ...draft.overridden } };
  if (!draft.overridden.context_window && derived.context_window !== null) {
    next.context_window = String(derived.context_window);
  }
  if (!draft.overridden.max_tokens && derived.max_tokens !== null) {
    next.max_tokens = String(derived.max_tokens);
  }
  if (!draft.overridden.input) next.input = [...derived.input];
  return next;
}

/**
 * Adopt freshly fetched router capabilities for one model, clearing the
 * override flags for the fields the router now reports. Unknown values are
 * left as they are: adopting must never invent a capability.
 */
export function adoptDshModelDraft(
  draft: DshModelDraft,
  details: ModelDetails | undefined,
): DshModelDraft {
  const derived = deriveDshModel(details);
  const next: DshModelDraft = {
    ...draft,
    overridden: { ...draft.overridden },
  };
  if (derived.context_window !== null) {
    next.context_window = String(derived.context_window);
    next.overridden.context_window = false;
  }
  if (derived.max_tokens !== null) {
    next.max_tokens = String(derived.max_tokens);
    next.overridden.max_tokens = false;
  }
  next.input = [...derived.input];
  next.overridden.input = false;
  return next;
}

export interface DshModelDraftError {
  context_window: boolean;
  max_tokens: boolean;
  input: boolean;
}

export function dshModelDraftError(draft: DshModelDraft): DshModelDraftError {
  return {
    context_window: parseToken(draft.context_window) === null,
    max_tokens: parseToken(draft.max_tokens) === null,
    input: draft.input.length === 0,
  };
}

export function buildDshModel(draft: DshModelDraft): DshModelConfig {
  const name = draft.name.trim();
  return {
    id: draft.id,
    ...(name.length > 0 ? { name } : {}),
    context_window: parseToken(draft.context_window) ?? 0,
    max_tokens: parseToken(draft.max_tokens) ?? 0,
    input: [...draft.input],
  };
}

export function dshModelDraftFromConfig(model: DshModelConfig): DshModelDraft {
  return {
    id: model.id,
    name: model.name ?? "",
    context_window: String(model.context_window),
    max_tokens: String(model.max_tokens),
    input: [...model.input],
    overridden: {
      context_window: true,
      max_tokens: true,
      input: true,
      name: model.name !== undefined,
    },
  };
}

/** Deterministic comparison form; mirrors `DshConfig::normalized()`. */
export function normalizeDshConfig(config: DshConfig): DshConfig {
  return {
    profiles: [...config.profiles].sort(),
    api_key_env: config.api_key_env,
    models: [...config.models]
      .map((model) => ({ ...model, input: [...model.input].sort() }))
      .sort((left, right) =>
        left.id < right.id ? -1 : left.id > right.id ? 1 : 0,
      ),
  };
}

export function isDshDirty(left: DshConfig, right: DshConfig): boolean {
  return (
    JSON.stringify(normalizeDshConfig(left)) !==
    JSON.stringify(normalizeDshConfig(right))
  );
}

export interface DshDraft {
  profiles: string[];
  api_key_env: string;
  models: DshModelDraft[];
}

/** Managed route the manager will derive for a set of models. */
export interface DshRoutePreview {
  route_key: string;
  api: string;
  modelIds: string[];
}

/** Route key and dsh protocol for a catalog protocol id; mirrors Rust. */
export function dshRouteForProtocol(protocol: string | undefined): {
  route_key: string;
  api: string;
} {
  switch (protocol) {
    case "openai-resp":
    case "openai-responses":
      return { route_key: "cRouterResp", api: "openai-responses" };
    case "anthropic-msg":
    case "anthropic-messages":
      return { route_key: "cRouterMsg", api: "anthropic-messages" };
    case "google":
    case "google-generative-ai":
      return { route_key: "cRouterGemini", api: "google-generative-ai" };
    default:
      return { route_key: "cRouterChat", api: "openai-completions" };
  }
}

/** Routes the manager derives for these models, grouped by protocol. */
export function deriveDshRoutes(
  models: Array<{ id: string }>,
  details: ModelDetails[] | undefined,
): DshRoutePreview[] {
  const groups = new Map<string, DshRoutePreview>();
  for (const model of models) {
    const detail = details?.find((entry) => entry.id === model.id);
    const route = dshRouteForProtocol(
      detail?.recommended_protocol ?? detail?.protocols?.[0],
    );
    const existing = groups.get(route.route_key);
    if (existing) existing.modelIds.push(model.id);
    else groups.set(route.route_key, { ...route, modelIds: [model.id] });
  }
  return [...groups.values()].sort((left, right) =>
    left.route_key < right.route_key ? -1 : 1,
  );
}

export function defaultDshDraft(
  state: DshState | undefined,
  applied: DshAppliedConfig | null | undefined,
  models: string[],
): DshDraft {
  if (applied) {
    return {
      profiles: [...applied.profiles],
      api_key_env: applied.api_key_env,
      models: models.map((id) => emptyDshModelDraft(id)),
    };
  }
  const available = selectableDshProfiles(state);
  const preferred = available.some(
    (profile) => profile.name === DSH_DEFAULT_PROFILE,
  )
    ? DSH_DEFAULT_PROFILE
    : (available[0]?.name ?? DSH_DEFAULT_PROFILE);
  return {
    profiles: available.length > 0 ? [preferred] : [],
    api_key_env: DSH_DEFAULT_REF,
    models: models.map((id) => emptyDshModelDraft(id)),
  };
}

/** Draft that reproduces a previously applied configuration. */
export function dshDraftFromApplied(applied: DshAppliedConfig): DshDraft {
  return {
    profiles: [...applied.profiles],
    api_key_env: applied.api_key_env,
    models: applied.routes
      .flatMap((route) => route.models)
      .map(dshModelDraftFromConfig),
  };
}

/** Reset a draft back to a previously applied route. */
export function dshDraftFromConfig(config: DshConfig): DshDraft {
  return {
    profiles: [...config.profiles],
    api_key_env: config.api_key_env,
    models: config.models.map(dshModelDraftFromConfig),
  };
}

export function buildDshConfig(draft: DshDraft): DshConfig {
  return {
    profiles: [...draft.profiles],
    api_key_env: draft.api_key_env,
    models: draft.models.map(buildDshModel),
  };
}
