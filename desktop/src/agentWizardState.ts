import {
  panelOperationAvailability,
  type PanelIssue,
  type PanelOperationAvailability,
  type PanelPhase,
  type WriteApprovals,
} from "./agentPanelState";
import type { ModelSelectionState } from "./agentModelDerivation";
import { normalize } from "./agentPanelState";
import type { AgentTarget } from "./agentPresentation";
import type {
  AgentDetection,
  AgentId,
  AgentMode,
  AgentModelsResult,
  AgentPreview,
  AgentState,
  DshConfig,
  ModelConfig,
  SharedAgentId,
} from "./ipc";

export type {
  PanelIssue,
  PanelPhase,
  WriteApprovals,
  PanelOperationAvailability,
};
export { panelOperationAvailability };

/** Steps the user drives; preview, write, and result follow the phase. */
export type EditableStep = "models" | "agents" | "configure";
export type WizardStep = EditableStep | "preview" | "write" | "result";

export const SHARED_AGENT_IDS: readonly SharedAgentId[] = [
  "claude",
  "opencode",
  "codex",
];

function inTargets(agents: AgentId[], agent: AgentId | undefined | null) {
  return typeof agent === "string" && agents.includes(agent as AgentId);
}

export const ALL_AGENT_IDS: readonly AgentId[] = [
  "claude",
  "opencode",
  "codex",
  "dsh",
];

export function sameSelection(
  left: ModelSelectionState,
  right: ModelSelectionState,
): boolean {
  return (
    left.primary === right.primary &&
    JSON.stringify([...left.models].sort()) ===
      JSON.stringify([...right.models].sort())
  );
}

/** External state that must not change under an unsaved draft. */
export function createExternalSnapshot(
  targets: AgentId[],
  detection: AgentDetection,
  discovery: AgentModelsResult,
): string {
  const states = new Map<AgentId, AgentState>(
    detection.agents.map((agent) => [agent.agent, agent]),
  );
  return JSON.stringify(
    normalize({
      targets: [...targets].sort(),
      agents: targets.map((id) => {
        const state = states.get(id);
        return {
          id,
          path: state?.path ?? null,
          format: state?.format ?? null,
          exists: state?.exists ?? null,
          writable: state?.writable ?? null,
          configured: state?.configured ?? null,
          invalid: state?.invalid ?? null,
          recovery: state?.recovery ?? null,
          dsh: id === "dsh" ? (state?.dsh ?? null) : null,
        };
      }),
      existing: discovery.existing.model_config,
      existingDsh: discovery.existing.dsh ?? null,
      unavailableModels: discovery.existing.unavailable_models,
      driftedAgents: [...discovery.existing.drifted_agents].sort(),
    }),
  );
}

export function targetsFor(
  targets: AgentId[],
  detection: AgentDetection | null,
): AgentTarget[] {
  if (!detection) return [];
  const result: AgentTarget[] = [];
  for (const id of targets) {
    const state = detection.agents.find((agent) => agent.agent === id);
    if (!state) continue;
    const mode: AgentMode | null = state.invalid
      ? state.recovery.eligible
        ? "rebuild"
        : null
      : state.writable
        ? "merge"
        : null;
    if (mode) result.push({ agent: id, mode });
  }
  return result;
}

/**
 * A preview belongs to exactly the selected Agents: no foreign fragments,
 * files, drift, or collisions, no state effect carrying an Agent, and rebuild
 * effects only for Agents that asked to rebuild.
 */
export function validatePreviewForTargets(
  preview: AgentPreview | null,
  targets: AgentTarget[],
): boolean {
  if (!preview || targets.length === 0) return false;
  const agents = targets.map((target) => target.agent);
  const shared = agents.filter((agent) => agent !== "dsh");
  for (const id of SHARED_AGENT_IDS) {
    if ((preview.model_config[id] !== undefined) !== shared.includes(id))
      return false;
  }
  if (preview.fragments.some((fragment) => !inTargets(agents, fragment.agent)))
    return false;
  if (preview.drifted_agents.some((agent) => !inTargets(agents, agent)))
    return false;
  if (
    preview.managed_collisions.some(
      (collision) => !inTargets(agents, collision.agent),
    )
  )
    return false;
  if (preview.files.some((effect) => !inTargets(agents, effect.agent)))
    return false;
  if (
    [preview.state_change, preview.state_backup].some(
      (effect) =>
        effect && ((effect.agent ?? "") !== "" || (effect.mode ?? "") !== ""),
    )
  )
    return false;
  const rebuildEffects = preview.files.filter(
    (effect) => effect.mode === "rebuild",
  );
  const unique = new Set(
    rebuildEffects.map((effect) => `${effect.agent}\0${effect.path}`),
  );
  if (unique.size !== rebuildEffects.length) return false;
  const rebuildTargets = targets
    .filter((target) => target.mode === "rebuild")
    .map((target) => target.agent);
  if (rebuildEffects.some((effect) => !inTargets(rebuildTargets, effect.agent)))
    return false;
  for (const agent of rebuildTargets) {
    if (!rebuildEffects.some((effect) => effect.agent === agent)) return false;
    if (
      preview.files.some(
        (effect) => effect.agent === agent && effect.mode === "merge",
      )
    )
      return false;
  }
  return true;
}

export function expectedApprovals(
  preview: AgentPreview,
  targets: AgentTarget[],
): WriteApprovals {
  return {
    managedOverwrite: preview.drifted_agents.length > 0,
    codexAuthChange: preview.requires_codex_auth_approval,
    rebuild: targets
      .filter((target) => target.mode === "rebuild")
      .map((target) => target.agent),
  };
}

export function sameApprovals(
  left: WriteApprovals,
  right: WriteApprovals,
): boolean {
  return (
    left.managedOverwrite === right.managedOverwrite &&
    left.codexAuthChange === right.codexAuthChange &&
    left.rebuild.length === right.rebuild.length &&
    left.rebuild.every((agent, index) => agent === right.rebuild[index])
  );
}

export function configIsDirty(
  config: ModelConfig | null,
  baseline: ModelConfig | null,
): boolean {
  if (!config || !baseline) return false;
  return (
    JSON.stringify(normalize(config)) !== JSON.stringify(normalize(baseline))
  );
}

export function dshIsDirty(
  draft: DshConfig | null,
  baseline: DshConfig | null,
): boolean {
  if (!draft || !baseline) return draft !== baseline;
  return JSON.stringify(draft) !== JSON.stringify(baseline);
}
