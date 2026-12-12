import {
  deriveDshModel,
  emptyDshModelDraft,
  refreshDshModelDraft,
  type DshModelDraft,
} from "./dshConfig";
import { rankClaudeModels } from "./claudeModelRanking";
import type {
  AgentId,
  ClaudeRole,
  DshAppliedConfig,
  DshModelConfig,
  ModelConfig,
  ModelDetails,
  ModelSelection,
  OpenCodeModelConfig,
} from "./ipc";

/** Models chosen in step 1 and the one that fills single-model slots. */
export interface ModelSelectionState {
  models: string[];
  primary: string | null;
}

export type CapabilityProvenance = "derived" | "manual" | "unknown";

const SHARED_AGENT_IDS = ["claude", "opencode", "codex"] as const;

export function detailsFor(
  details: ModelDetails[],
  id: string,
): ModelDetails | undefined {
  return details.find((detail) => detail.id === id);
}

function positiveToken(value: number | undefined): number | null {
  return typeof value === "number" && Number.isInteger(value) && value > 0
    ? value
    : null;
}

export function contextWindow(
  details: ModelDetails | undefined,
): number | null {
  return positiveToken(details?.context_window ?? details?.context_length);
}

/** Default a newly chosen Claude model to 1M only when the catalog proves it. */
export function claudeModelSelection(
  model: string,
  details: ModelDetails[],
): ModelSelection {
  const context = contextWindow(detailsFor(details, model));
  return context !== null && context > 1_000_000
    ? { model, context: "1m" }
    : { model };
}

function hasClaude1m(claude: NonNullable<ModelConfig["claude"]>): boolean {
  return [
    claude.primary,
    claude.haiku,
    claude.sonnet,
    claude.opus,
    claude.fable,
  ].some((role) => role && "model" in role && role.context === "1m");
}

export function maxOutput(details: ModelDetails | undefined): number | null {
  return positiveToken(details?.max_output ?? details?.max_completion_tokens);
}

/**
 * True when the catalog states anything about modalities at all. A detail
 * object that says nothing must read as unknown, not as "text only".
 */
function statesModalities(details: ModelDetails): boolean {
  return [
    details.vision,
    details.pdf,
    details.audio_input,
    details.video_input,
    details.image_output,
    details.audio_output,
  ].some((value) => typeof value === "boolean");
}

export function inputModalities(
  details: ModelDetails | undefined,
): Array<"text" | "audio" | "image" | "video" | "pdf"> | null {
  if (!details || !statesModalities(details)) return null;
  const modalities: Array<"text" | "audio" | "image" | "video" | "pdf"> = [
    "text",
  ];
  if (details.audio_input === true) modalities.push("audio");
  if (details.vision === true) modalities.push("image");
  if (details.video_input === true) modalities.push("video");
  if (details.pdf === true) modalities.push("pdf");
  return modalities;
}

export function outputModalities(
  details: ModelDetails | undefined,
): Array<"text" | "audio" | "image" | "video" | "pdf"> | null {
  if (!details || !statesModalities(details)) return null;
  const modalities: Array<"text" | "audio" | "image" | "video" | "pdf"> = [
    "text",
  ];
  if (details.audio_output === true) modalities.push("audio");
  if (details.image_output === true) modalities.push("image");
  return modalities;
}

/**
 * Capabilities a catalog detail can prove for one OpenCode model. Anything the
 * catalog does not state stays `undefined` so the form can mark it unknown
 * instead of inventing a value.
 */
export function deriveOpenCodeModel(
  details: ModelDetails | undefined,
): Partial<OpenCodeModelConfig> {
  if (!details) return {};
  const derived: Partial<OpenCodeModelConfig> = {};
  const context = contextWindow(details);
  const output = maxOutput(details);
  // `limit` needs both halves; a half-known limit is not written.
  if (context !== null && output !== null) {
    derived.limit = { context, output };
  }
  const input = inputModalities(details);
  const out = outputModalities(details);
  if (input && out) derived.modalities = { input, output: out };
  if (typeof details.reasoning === "boolean")
    derived.reasoning = details.reasoning;
  if (typeof details.tools === "boolean") derived.tool_call = details.tools;
  return derived;
}

export function deriveClaudeCapabilities(details: ModelDetails | undefined): {
  context_window?: number;
  max_output_tokens?: number;
} {
  const context = contextWindow(details);
  const output = maxOutput(details);
  return {
    ...(context !== null ? { context_window: context } : {}),
    ...(output !== null ? { max_output_tokens: output } : {}),
  };
}

export function deriveCodexCapabilities(details: ModelDetails | undefined): {
  context_window?: number;
} {
  const context = contextWindow(details);
  return context !== null ? { context_window: context } : {};
}

function sameValue(left: unknown, right: unknown): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

/**
 * Where a capability value came from: the catalog, the user, or nowhere yet.
 * The form renders this so an absent catalog detail reads as unknown rather
 * than as an empty field the user has to guess about.
 */
export function capabilityProvenance(
  current: unknown,
  derived: unknown,
): CapabilityProvenance {
  if (derived === undefined)
    return current === undefined ? "unknown" : "manual";
  if (current === undefined) return "unknown";
  return sameValue(current, derived) ? "derived" : "manual";
}

/**
 * Fill only fields the draft does not define yet. A defined field is a user
 * value and survives a catalog refresh.
 */
function fillUndefined<T extends object>(draft: T, derived: Partial<T>): T {
  const next = { ...draft } as Record<string, unknown>;
  for (const [key, value] of Object.entries(derived)) {
    if (value === undefined) continue;
    if (next[key] === undefined) next[key] = value;
  }
  return next as T;
}

/**
 * Re-derive a value after the catalog or the primary model changed: a value
 * that still equals the previous derivation was never edited, so it follows the
 * new derivation; anything else is the user's and stays.
 */
function followDerivation(
  current: unknown,
  previousDerived: unknown,
  nextDerived: unknown,
): unknown {
  if (current === undefined) return nextDerived;
  if (!sameValue(current, previousDerived)) return current;
  return nextDerived;
}

function claudeSection(
  selection: ModelSelectionState,
  details: ModelDetails[],
  existing: ModelConfig["claude"] | undefined,
  previous: ModelConfig["claude"] | undefined,
  previousPrimary: string | null,
  manualFields: ReadonlySet<string>,
  excluded: ReadonlySet<string>,
  requireManualPrimary: boolean,
): ModelConfig["claude"] {
  const stored = previous ?? existing;
  const manual =
    !previous && existing
      ? new Set(["primary", "haiku", "sonnet", "opus", "fable"])
      : manualFields;
  const handledUnknown = new Set(excluded);
  if (stored) {
    for (const field of [
      "primary",
      "haiku",
      "sonnet",
      "opus",
      "fable",
    ] as const) {
      const value = stored[field];
      if (manual.has(field) && value && "model" in value)
        handledUnknown.add(value.model);
    }
  }
  const ranking = rankClaudeModels(selection.models, details, handledUnknown);
  // A catalog refresh with missing scores must not replace an existing mapping.
  const automatic = stored?.primary.model ? ranking.mapping : ranking.suggested;
  const primary =
    manual.has("primary") && stored
      ? stored.primary.model
      : requireManualPrimary
        ? ""
        : (automatic?.primary ?? stored?.primary.model ?? "");
  const derived = deriveClaudeCapabilities(detailsFor(details, primary));
  const previousDerived = deriveClaudeCapabilities(
    detailsFor(details, previous?.primary.model ?? previousPrimary ?? primary),
  );
  const role = (name: "haiku" | "sonnet" | "opus"): ClaudeRole => {
    const current = stored?.[name];
    if (manual.has(name) && current) {
      if (!previous && "model" in current && !current.context)
        return { ...current, ...claudeModelSelection(current.model, details) };
      return current;
    }
    return automatic
      ? claudeModelSelection(automatic[name], details)
      : (current ?? { model: "" });
  };
  const fable =
    manual.has("fable") && stored
      ? !previous &&
        stored.fable &&
        "model" in stored.fable &&
        !stored.fable.context
        ? {
            ...stored.fable,
            ...claudeModelSelection(stored.fable.model, details),
          }
        : stored.fable
      : automatic
        ? claudeModelSelection(automatic.fable, details)
        : stored?.fable;
  const result: NonNullable<ModelConfig["claude"]> = {
    primary:
      manual.has("primary") && stored
        ? !previous && !stored.primary.context
          ? { ...stored.primary, ...claudeModelSelection(primary, details) }
          : stored.primary
        : claudeModelSelection(primary, details),
    haiku: role("haiku"),
    sonnet: role("sonnet"),
    opus: role("opus"),
    ...(fable ? { fable } : {}),
    context_window: followDerivation(
      previous ? previous.context_window : existing?.context_window,
      previousDerived.context_window,
      derived.context_window,
    ) as number | undefined,
    max_output_tokens: followDerivation(
      previous?.max_output_tokens ?? existing?.max_output_tokens,
      previousDerived.max_output_tokens,
      derived.max_output_tokens,
    ) as number | undefined,
  };
  // The protocol rejects a numeric global window alongside any 1M role.
  // Never discard a stored or manually overridden window to resolve this.
  if (
    hasClaude1m(result) &&
    ((previous && previous.context_window === undefined) ||
      (existing?.context_window === undefined &&
        (result.context_window === derived.context_window ||
          result.context_window === previousDerived.context_window)))
  ) {
    result.context_window = undefined;
  }
  return result;
}

function openCodeSection(
  selection: ModelSelectionState,
  details: ModelDetails[],
  existing: ModelConfig["opencode"] | undefined,
  previous: ModelConfig["opencode"] | undefined,
): ModelConfig["opencode"] {
  const models: Record<string, OpenCodeModelConfig> = {};
  for (const id of selection.models) {
    const base = previous?.models?.[id] ?? existing?.models?.[id] ?? {};
    models[id] = fillUndefined(
      base,
      deriveOpenCodeModel(detailsFor(details, id)),
    );
  }
  return { models, default_model: selection.primary ?? "" };
}

function codexSection(
  selection: ModelSelectionState,
  details: ModelDetails[],
  existing: ModelConfig["codex"] | undefined,
  previous: ModelConfig["codex"] | undefined,
  previousPrimary: string | null,
): ModelConfig["codex"] {
  const primary = selection.primary ?? "";
  const derived = deriveCodexCapabilities(detailsFor(details, primary));
  const previousDerived = deriveCodexCapabilities(
    detailsFor(details, previousPrimary ?? primary),
  );
  const base = { ...(existing ?? {}), ...(previous ?? {}) };
  return {
    ...base,
    model: primary,
    context_window: followDerivation(
      previous?.context_window ?? existing?.context_window,
      previousDerived.context_window,
      derived.context_window,
    ) as number | undefined,
  };
}

export interface BuildDraftInput {
  targets: AgentId[];
  selection: ModelSelectionState;
  details: ModelDetails[];
  existing: Partial<ModelConfig>;
  /** Previous draft and primary, so user edits survive a re-derivation. */
  previous?: { config: ModelConfig | null; primary: string | null };
  claudeManualFields?: ReadonlySet<string>;
  claudeExcluded?: ReadonlySet<string>;
  claudeRequireManualPrimary?: boolean;
}

/**
 * Build the shared v1 document for the selected Agents from the selected
 * models. Only selected Agents get a section; dsh never contributes one.
 */
export function buildModelConfig(input: BuildDraftInput): ModelConfig {
  const { targets, selection, details, existing, previous } = input;
  const config: ModelConfig = { version: 1 };
  if (targets.includes("claude")) {
    config.claude = claudeSection(
      selection,
      details,
      existing.claude,
      previous?.config?.claude,
      previous?.primary ?? null,
      input.claudeManualFields ?? new Set(),
      input.claudeExcluded ?? new Set(),
      input.claudeRequireManualPrimary ?? false,
    );
  }
  if (targets.includes("opencode")) {
    config.opencode = openCodeSection(
      selection,
      details,
      existing.opencode,
      previous?.config?.opencode,
    );
  }
  if (targets.includes("codex")) {
    config.codex = codexSection(
      selection,
      details,
      existing.codex,
      previous?.config?.codex,
      previous?.primary ?? null,
    );
  }
  return config;
}

/** Shared-v1 sections that must exist for the selected Agents. */
export function selectedSharedAgents(targets: AgentId[]) {
  return SHARED_AGENT_IDS.filter((agent) => targets.includes(agent));
}

/**
 * dsh model drafts for the selection. A draft the user already edited keeps
 * its values and override flags; a model already on the route keeps its stored
 * values as overrides; a newly selected model starts from catalog details.
 */
export function buildDshModelDrafts(
  selection: ModelSelectionState,
  details: ModelDetails[],
  applied: DshAppliedConfig | null | undefined,
  previousDrafts?: DshModelDraft[] | null,
): DshModelDraft[] {
  const storedModels = (applied?.routes ?? []).flatMap((route) => route.models);
  return selection.models.map((id) => {
    const previous = previousDrafts?.find((draft) => draft.id === id);
    if (previous)
      return refreshDshModelDraft(previous, detailsFor(details, id));
    const stored = storedModels.find((model) => model.id === id);
    const draft = stored
      ? {
          ...emptyDshModelDraft(id),
          name: stored.name ?? "",
          context_window: String(stored.context_window),
          max_tokens: String(stored.max_tokens),
          input: [...stored.input],
          overridden: {
            context_window: true,
            max_tokens: true,
            input: true,
            name: stored.name !== undefined,
          },
        }
      : emptyDshModelDraft(id);
    return refreshDshModelDraft(draft, detailsFor(details, id));
  });
}

/**
 * Force freshly fetched capabilities into the document for one model. This is
 * the explicit "adopt router values" action, so it overwrites whatever the
 * draft held for the fields the catalog states.
 */
export function adoptModelCapabilities(
  config: ModelConfig,
  targets: AgentId[],
  modelId: string,
  details: ModelDetails | undefined,
  primary: string | null,
): ModelConfig {
  const next: ModelConfig = { ...config };
  if (targets.includes("opencode") && next.opencode) {
    const derived = deriveOpenCodeModel(details);
    const current = next.opencode.models[modelId] ?? {};
    const merged: OpenCodeModelConfig = { ...current };
    for (const [key, value] of Object.entries(derived)) {
      if (value === undefined) delete (merged as Record<string, unknown>)[key];
      else (merged as Record<string, unknown>)[key] = value;
    }
    next.opencode = {
      ...next.opencode,
      models: { ...next.opencode.models, [modelId]: merged },
    };
  }
  if (targets.includes("claude") && next.claude?.primary.model === modelId) {
    const derived = deriveClaudeCapabilities(details);
    const claude = { ...next.claude };
    if (derived.context_window === undefined || hasClaude1m(claude))
      delete claude.context_window;
    else claude.context_window = derived.context_window;
    if (derived.max_output_tokens === undefined)
      delete claude.max_output_tokens;
    else claude.max_output_tokens = derived.max_output_tokens;
    next.claude = claude;
  }
  if (primary === modelId) {
    if (targets.includes("codex") && next.codex) {
      const derived = deriveCodexCapabilities(details);
      const codex = { ...next.codex };
      if (derived.context_window === undefined) delete codex.context_window;
      else codex.context_window = derived.context_window;
      next.codex = codex;
    }
  }
  return next;
}

/** dsh models the current route holds that the selection no longer covers. */
export function droppedDshModels(
  selection: ModelSelectionState,
  applied: DshAppliedConfig | null | undefined,
): DshModelConfig[] {
  return (applied?.routes ?? [])
    .flatMap((route) => route.models)
    .filter((model) => !selection.models.includes(model.id));
}

/** Capability summary shown next to a model in step 1. */
export function capabilitySummary(details: ModelDetails | undefined): {
  context: number | null;
  output: number | null;
  input: Array<"text" | "audio" | "image" | "video" | "pdf"> | null;
  reasoning: boolean | null;
  tools: boolean | null;
} {
  return {
    context: contextWindow(details),
    output: maxOutput(details),
    input: inputModalities(details),
    reasoning:
      typeof details?.reasoning === "boolean" ? details.reasoning : null,
    tools: typeof details?.tools === "boolean" ? details.tools : null,
  };
}

/** dsh capability derivation re-exported so the wizard has one import site. */
export { deriveDshModel };
export type { ModelSelection };
