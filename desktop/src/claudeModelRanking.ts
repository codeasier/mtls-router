import type { ClaudeModelConfig, ModelDetails } from "./ipc";

export type ClaudeProtocolStatus = "supported" | "unsupported" | "unknown";

export function claudeProtocolStatus(
  detail: ModelDetails | undefined,
): ClaudeProtocolStatus {
  const legacy = detail?.accepted_protocols === undefined;
  const protocols = legacy ? detail?.protocols : detail.accepted_protocols;
  if (
    !Array.isArray(protocols) ||
    protocols.length > 32 ||
    protocols.some(
      (protocol) =>
        typeof protocol !== "string" ||
        protocol.length === 0 ||
        new TextEncoder().encode(protocol).length > 128 ||
        Array.from(protocol).some((character) => {
          const code = character.codePointAt(0)!;
          return code <= 31 || (code >= 127 && code <= 159);
        }),
    )
  )
    return "unknown";
  if (protocols.includes("anthropic-messages")) return "supported";
  return legacy ? "unknown" : "unsupported";
}

export function claudeCapabilityScore(
  detail: ModelDetails | undefined,
): number | null {
  const score = detail?.capability_score;
  return typeof score === "number" &&
    Number.isInteger(score) &&
    score >= 0 &&
    score <= 100
    ? score
    : null;
}

/** Rank only eligible selected models; unknown scores require explicit handling. */
export function rankClaudeModels(
  selected: string[],
  details: ModelDetails[],
  handledUnknown: ReadonlySet<string> = new Set(),
) {
  const candidates = selected.map((id, index) => {
    const detail = details.find((entry) => entry.id === id);
    return {
      id,
      index,
      protocol: claudeProtocolStatus(detail),
      native:
        Array.isArray(detail?.protocols) &&
        detail.protocols.includes("anthropic-messages"),
      score: claudeCapabilityScore(detail),
    };
  });
  const unhandled = candidates.filter(
    (candidate) =>
      candidate.protocol === "supported" &&
      candidate.score === null &&
      !handledUnknown.has(candidate.id),
  );
  const ranked = candidates
    .filter(
      (candidate): candidate is typeof candidate & { score: number } =>
        candidate.protocol === "supported" && candidate.score !== null,
    )
    .sort((a, b) => b.score - a.score || a.index - b.index);
  const tier = (index: number) =>
    ranked[Math.min(index, ranked.length - 1)]?.id;
  // Prefill from scored models, but require resolution before explicit remapping.
  const suggested = ranked.length
    ? {
        primary: tier(0)!,
        fable: tier(0)!,
        opus: tier(1)!,
        sonnet: tier(2)!,
        haiku: tier(3)!,
      }
    : null;
  return {
    candidates,
    unhandled,
    ranked,
    suggested,
    mapping: unhandled.length === 0 ? suggested : null,
  };
}

export function inspectClaudeMapping(
  selected: string[],
  details: ModelDetails[],
  config: ClaudeModelConfig,
  manualFields: ReadonlySet<string>,
  excluded: ReadonlySet<string>,
) {
  const handled = new Set(excluded);
  const invalid: Array<{ role: string; model: string; reason: string }> = [];
  for (const role of ["primary", "fable", "opus", "sonnet", "haiku"] as const) {
    const value = config[role];
    if (!value && role === "fable") continue;
    const model =
      value && "model" in value ? value.model : config.primary.model;
    if (value && "model" in value && manualFields.has(role)) handled.add(model);
    const detail = details.find((entry) => entry.id === model);
    const protocol = claudeProtocolStatus(detail);
    const reason = !model
      ? "missing"
      : !selected.includes(model)
        ? "unselected"
        : protocol;
    if (reason !== "supported") invalid.push({ role, model, reason });
  }
  const ranked = rankClaudeModels(selected, details, handled);
  return {
    ...ranked,
    invalid,
    valid: ranked.unhandled.length === 0 && invalid.length === 0,
  };
}
