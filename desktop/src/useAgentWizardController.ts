import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import {
  validateConfigForTargets,
  type AgentConfigDraftState,
} from "./AgentConfigFields";
import {
  adoptDshModelDraft,
  buildDshConfig,
  defaultDshDraft,
  validateDshConfig,
  type DshDraft,
  type DshValidationError,
} from "./dshConfig";
import {
  adoptModelCapabilities,
  buildDshModelDrafts,
  buildModelConfig,
  detailsFor,
  droppedDshModels,
  type ModelSelectionState,
} from "./agentModelDerivation";
import { inspectClaudeMapping, rankClaudeModels } from "./claudeModelRanking";
import { completeAgentDetection } from "./agentPresentation";
import {
  ALL_AGENT_IDS,
  configIsDirty,
  createExternalSnapshot,
  dshIsDirty,
  expectedApprovals,
  panelOperationAvailability,
  sameApprovals,
  sameSelection,
  targetsFor,
  validatePreviewForTargets,
  type EditableStep,
  type PanelIssue,
  type PanelOperationAvailability,
  type PanelPhase,
  type WizardStep,
  type WriteApprovals,
} from "./agentWizardState";
import type {
  AgentDetection,
  AgentId,
  AgentModelsResult,
  AgentPreview,
  AgentWriteResult,
  CatalogUpdate,
  CredentialSummary,
  DesktopApi,
  DshAppliedConfig,
  DshConfig,
  ModelConfig,
  ModelDetails,
} from "./ipc";
import type { AgentTarget } from "./agentPresentation";

/** Read-only catalog probe state; never blocks the wizard. */
export interface CatalogProbeState {
  status: "checking" | "ok" | "unconfirmed";
  models: string[];
  details: ModelDetails[];
  update: CatalogUpdate | null;
}

function emptyCatalogProbe(
  status: CatalogProbeState["status"],
): CatalogProbeState {
  return { status, models: [], details: [], update: null };
}

interface OwnedFlow {
  api: DesktopApi;
  id: string;
  destroying: boolean;
  attempts: number;
  retryTimer: ReturnType<typeof setTimeout> | null;
}

interface FlowRef {
  current: OwnedFlow | null;
}

interface WizardSnapshot {
  phase: PanelPhase;
  detection: AgentDetection | null;
  credential: CredentialSummary | null;
  /** Discovery for every Agent; feeds step 1 and step 2. */
  catalog: AgentModelsResult | null;
  /** Discovery bound to `targets`; preview and write use this flow. */
  flow: AgentModelsResult | null;
  flowTargets: AgentId[];
  selection: ModelSelectionState;
  initialSelection: ModelSelectionState;
  targets: AgentId[];
  config: ModelConfig | null;
  configBaseline: ModelConfig | null;
  externalBaseline: string | null;
  dshDraft: DshDraft | null;
  dshBaseline: DshConfig | null;
  draftState: AgentConfigDraftState;
  preview: AgentPreview | null;
  result: AgentWriteResult | null;
  issue: PanelIssue | null;
  catalogProbe: CatalogProbeState | null;
  /** Selection entries a re-bound flow no longer offers. */
  droppedModels: string[];
  claudeManualFields: string[];
  claudeExcluded: string[];
  claudeRetained: ModelConfig["claude"] | null;
  claudeAutoPrimaryApproved: boolean;
  editableStep: EditableStep;
}

export interface AgentWizardController {
  phase: PanelPhase;
  step: WizardStep;
  detection: AgentDetection | null;
  credential: CredentialSummary | null;
  models: string[];
  details: ModelDetails[];
  selection: ModelSelectionState;
  targets: AgentId[];
  targetStates: AgentTarget[];
  config: ModelConfig | null;
  dshDraft: DshDraft | null;
  dshErrors: DshValidationError[];
  draftState: AgentConfigDraftState;
  preview: AgentPreview | null;
  result: AgentWriteResult | null;
  issue: PanelIssue | null;
  dirty: boolean;
  busy: boolean;
  operations: PanelOperationAvailability;
  catalogProbe: CatalogProbeState | null;
  droppedModels: string[];
  claudeExcluded: string[];
  claudeMapping: ReturnType<typeof inspectClaudeMapping> | null;
  claudeManualFields: string[];
  canAutoAssignClaude: boolean;
  autoAssignClaude(): void;
  toggleClaudeExcluded(model: string): void;
  flow: AgentModelsResult | null;
  toggleModel(model: string): void;
  selectModels(ids: string[], selected: boolean): void;
  setPrimary(model: string): void;
  toggleTarget(agent: AgentId): void;
  goToStep(step: EditableStep): void;
  setConfig(config: ModelConfig): void;
  setDshDraft(draft: DshDraft): void;
  setDraftState(state: AgentConfigDraftState): void;
  probeCatalog(): Promise<void>;
  adoptCatalogValues(modelId: string): void;
  generatePreview(): Promise<void>;
  returnToEditing(): void;
  dismissResult(): void;
  write(approvals: WriteApprovals): Promise<void>;
  refresh(): Promise<void>;
  resolveConflict(choice: "preserve" | "discard"): void;
  retryBlockedDraft(): Promise<void>;
  discardBlockedDraft(): Promise<void>;
  importConfig(file: File): Promise<void>;
  exportConfig(): Promise<void>;
}

export interface AgentWizardControllerOptions {
  api: DesktopApi;
  onDirtyChange(dirty: boolean): void;
}

const MAX_DESTROY_ATTEMPTS = 4;

function errorCode(error: unknown, fallback: string) {
  return typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof (error as { code?: unknown }).code === "string"
    ? (error as { code: string }).code
    : fallback;
}

function destroyOwnedFlow(owner: OwnedFlow, pending: FlowRef[]) {
  if (owner.destroying) return;
  owner.destroying = true;
  void owner.api
    .destroyAgentModelFlow(owner.id)
    .catch(() => undefined)
    .finally(() => {
      const queue = pending.find(
        (ref) => ref.current?.api === owner.api && ref.current?.id === owner.id,
      );
      if (!queue) return;
      queue.current = null;
    });
}

function retryPendingFlows(pending: FlowRef[]) {
  for (const ref of pending) {
    const flow = ref.current;
    if (!flow || !flow.destroying) continue;
    if (flow.attempts >= MAX_DESTROY_ATTEMPTS) continue;
    flow.attempts += 1;
    flow.destroying = false;
    destroyOwnedFlow(flow, pending);
  }
}

function emptySnapshot(): WizardSnapshot {
  return {
    phase: { kind: "loading" },
    detection: null,
    credential: null,
    catalog: null,
    flow: null,
    flowTargets: [],
    selection: { models: [], primary: null },
    initialSelection: { models: [], primary: null },
    targets: [],
    config: null,
    configBaseline: null,
    externalBaseline: null,
    dshDraft: null,
    dshBaseline: null,
    draftState: { error: "", hasLocalDraft: false },
    preview: null,
    result: null,
    issue: null,
    catalogProbe: null,
    droppedModels: [],
    claudeManualFields: [],
    claudeExcluded: [],
    claudeRetained: null,
    claudeAutoPrimaryApproved: false,
    editableStep: "models",
  };
}

/** Models an existing configuration already references. */
function selectionFromExisting(
  existing: Partial<ModelConfig>,
  appliedDsh: DshAppliedConfig | null | undefined,
  available: string[],
): ModelSelectionState {
  const models: string[] = [];
  const push = (id: string | undefined) => {
    if (id && available.includes(id) && !models.includes(id)) models.push(id);
  };
  const claude = existing.claude;
  if (claude) {
    push(claude.primary?.model);
    for (const role of [
      claude.haiku,
      claude.sonnet,
      claude.opus,
      claude.fable,
    ]) {
      if (role && "model" in role) push(role.model);
    }
  }
  for (const id of Object.keys(existing.opencode?.models ?? {})) push(id);
  push(existing.codex?.model);
  for (const route of appliedDsh?.routes ?? []) {
    for (const model of route.models) push(model.id);
  }
  const primary =
    [
      existing.codex?.model,
      claude?.primary?.model,
      existing.opencode?.default_model,
    ].find(
      (id): id is string => typeof id === "string" && models.includes(id),
    ) ??
    models[0] ??
    null;
  return { models, primary };
}

function dshErrorsFor(
  draft: DshDraft | null,
  detection: AgentDetection | null,
): DshValidationError[] {
  if (!draft) return [];
  const state = detection?.agents.find((agent) => agent.agent === "dsh")?.dsh;
  return validateDshConfig(buildDshConfig(draft), state);
}

function rebuildDrafts(
  current: WizardSnapshot,
  next: {
    selection: ModelSelectionState;
    targets: AgentId[];
    source: AgentModelsResult;
  },
): { config: ModelConfig; dshDraft: DshDraft | null } {
  const details = next.source.model_details ?? [];
  const existing = next.source.existing.model_config;
  const previousConfig =
    current.claudeRetained && !current.config?.claude
      ? {
          ...(current.config ?? { version: 1 as const }),
          claude: current.claudeRetained,
        }
      : current.config;
  const previous = previousConfig
    ? { config: previousConfig, primary: current.selection.primary }
    : undefined;
  const config = buildModelConfig({
    targets: next.targets,
    selection: next.selection,
    details,
    existing,
    previous,
    claudeManualFields: new Set(current.claudeManualFields),
    claudeExcluded: new Set(current.claudeExcluded),
    claudeRequireManualPrimary:
      (next.source.existing.unavailable_models.claude?.length ?? 0) > 0 &&
      !current.claudeManualFields.includes("primary") &&
      !current.claudeAutoPrimaryApproved,
  });
  if (!next.targets.includes("dsh")) return { config, dshDraft: null };
  const state = current.detection?.agents.find(
    (agent) => agent.agent === "dsh",
  )?.dsh;
  const stored = next.source.existing.dsh ?? null;
  const base =
    current.dshDraft ?? defaultDshDraft(state, stored, next.selection.models);
  return {
    config,
    dshDraft: {
      ...base,
      models: buildDshModelDrafts(
        next.selection,
        details,
        stored,
        current.dshDraft?.models ?? null,
      ),
    },
  };
}

export function useAgentWizardController({
  api,
  onDirtyChange,
}: AgentWizardControllerOptions): AgentWizardController {
  const [snapshot, setSnapshot] = useState<WizardSnapshot>(emptySnapshot);
  const snapshotRef = useRef(snapshot);
  const generationRef = useRef(0);
  const activeFlowRef = useRef<OwnedFlow | null>(null);
  const pendingDestroyRef = useRef<FlowRef[]>([]);
  const probedRef = useRef(false);
  const rebindingRef = useRef(false);
  const reportDirty = useEffectEvent(onDirtyChange);

  const commit = useCallback(
    (update: (current: WizardSnapshot) => WizardSnapshot) => {
      const next = update(snapshotRef.current);
      snapshotRef.current = next;
      setSnapshot(next);
    },
    [],
  );

  const adoptFlow = useCallback(
    (discovered: AgentModelsResult): OwnedFlow => {
      const flow: OwnedFlow = {
        api,
        id: discovered.flow_id.trim(),
        destroying: false,
        attempts: 0,
        retryTimer: null,
      };
      const previous = activeFlowRef.current;
      activeFlowRef.current = flow;
      if (previous && previous.id !== flow.id) {
        destroyOwnedFlow(previous, pendingDestroyRef.current);
      }
      return flow;
    },
    [api],
  );

  const load = useCallback(async () => {
    const generation = ++generationRef.current;
    const current = () => generation === generationRef.current;
    commit(() => emptySnapshot());

    let detected: AgentDetection;
    try {
      const complete = completeAgentDetection(await api.detectAgents());
      if (!complete) throw { code: "AGENT_DETECT_FAILED" };
      detected = complete;
    } catch (error) {
      if (!current()) return;
      commit(() => ({
        ...emptySnapshot(),
        phase: {
          kind: "readonly",
          reason: {
            kind: "catalog",
            code: errorCode(error, "AGENT_DETECT_FAILED"),
          },
        },
      }));
      return;
    }

    let summary: CredentialSummary;
    try {
      summary = await api.getCredential();
    } catch (error) {
      if (!current()) return;
      commit(() => ({
        ...emptySnapshot(),
        detection: detected,
        phase: {
          kind: "readonly",
          reason: {
            kind: "credential",
            code: errorCode(error, "CREDENTIAL_IO_ERROR"),
          },
        },
      }));
      return;
    }
    if (!summary.present) {
      if (!current()) return;
      commit(() => ({
        ...emptySnapshot(),
        detection: detected,
        credential: summary,
        phase: {
          kind: "readonly",
          reason: { kind: "credential", code: "CREDENTIAL_NOT_FOUND" },
        },
      }));
      return;
    }

    let catalog: AgentModelsResult;
    try {
      retryPendingFlows(pendingDestroyRef.current);
      catalog = await api.discoverModels([...ALL_AGENT_IDS]);
      if (!catalog.flow_id.trim()) throw { code: "MODEL_RESPONSE_INVALID" };
    } catch (error) {
      if (!current()) return;
      const code = errorCode(error, "MODEL_DISCOVERY_FAILED");
      commit(() => ({
        ...emptySnapshot(),
        detection: detected,
        credential: summary,
        phase: {
          kind: "readonly",
          reason: code.startsWith("CREDENTIAL_")
            ? { kind: "credential", code }
            : { kind: "catalog", code },
        },
      }));
      return;
    }
    if (!current()) {
      void api.destroyAgentModelFlow(catalog.flow_id).catch(() => undefined);
      return;
    }

    adoptFlow(catalog);
    const selection = selectionFromExisting(
      catalog.existing.model_config,
      catalog.existing.dsh ?? null,
      catalog.models,
    );
    const built = rebuildDrafts(
      { ...emptySnapshot(), detection: detected },
      { selection, targets: [], source: catalog },
    );
    commit(() => ({
      ...emptySnapshot(),
      phase: { kind: "editing", refresh: { kind: "idle" } },
      detection: detected,
      credential: summary,
      catalog,
      flow: catalog,
      flowTargets: [...ALL_AGENT_IDS],
      selection,
      initialSelection: selection,
      config: built.config,
      configBaseline: built.config,
      externalBaseline: createExternalSnapshot([], detected, catalog),
      dshDraft: null,
      dshBaseline: null,
    }));
  }, [api, adoptFlow, commit]);

  useLayoutEffect(() => {
    void load();
    const pending = pendingDestroyRef.current;
    return () => {
      generationRef.current += 1;
      const flow = activeFlowRef.current;
      activeFlowRef.current = null;
      if (flow) destroyOwnedFlow(flow, pending);
    };
  }, [load]);

  /** Re-bind the discovery flow when the Agent selection changes. */
  const rebindFlow = useCallback(
    async (targets: AgentId[]) => {
      const current = snapshotRef.current;
      if (
        !current.catalog ||
        targets.length === 0 ||
        rebindingRef.current ||
        JSON.stringify([...targets].sort()) ===
          JSON.stringify([...current.flowTargets].sort())
      )
        return;
      rebindingRef.current = true;
      const generation = generationRef.current;
      commit((latest) => ({
        ...latest,
        phase: { kind: "editing", refresh: { kind: "checking" } },
        preview: null,
        result: null,
      }));
      try {
        retryPendingFlows(pendingDestroyRef.current);
        const discovered = await api.discoverModels(targets);
        if (!discovered.flow_id.trim())
          throw { code: "MODEL_RESPONSE_INVALID" };
        if (generation !== generationRef.current) {
          void api
            .destroyAgentModelFlow(discovered.flow_id)
            .catch(() => undefined);
          return;
        }
        adoptFlow(discovered);
        commit((latest) => {
          const available = new Set(discovered.models);
          const dropped = latest.selection.models.filter(
            (model) => !available.has(model),
          );
          const models = latest.selection.models.filter((model) =>
            available.has(model),
          );
          const primary =
            latest.selection.primary &&
            models.includes(latest.selection.primary)
              ? latest.selection.primary
              : (models[0] ?? null);
          const selection = { models, primary };
          const built = rebuildDrafts(latest, {
            selection,
            targets,
            source: discovered,
          });
          return {
            ...latest,
            phase: { kind: "editing", refresh: { kind: "idle" } },
            flow: discovered,
            flowTargets: [...targets],
            selection,
            droppedModels: dropped,
            config: built.config,
            claudeRetained: built.config.claude ?? latest.claudeRetained,
            claudeManualFields:
              !latest.config?.claude &&
              !latest.claudeRetained &&
              discovered.existing.model_config.claude
                ? ["primary", "haiku", "sonnet", "opus", "fable"]
                : latest.claudeManualFields,
            dshDraft: built.dshDraft,
            dshBaseline: built.dshDraft ? buildDshConfig(built.dshDraft) : null,
            externalBaseline: createExternalSnapshot(
              targets,
              latest.detection!,
              discovered,
            ),
          };
        });
      } catch (error) {
        if (generation !== generationRef.current) return;
        commit((latest) => ({
          ...latest,
          phase: {
            kind: "editing",
            refresh: {
              kind: "failed",
              code: errorCode(error, "MODEL_DISCOVERY_FAILED"),
            },
          },
        }));
      } finally {
        rebindingRef.current = false;
      }
    },
    [api, adoptFlow, commit],
  );

  const applySelection = useCallback(
    (next: (current: ModelSelectionState) => ModelSelectionState) => {
      commit((current) => {
        if (
          current.phase.kind !== "editing" ||
          !current.catalog ||
          !current.flow
        )
          return current;
        const selection = next(current.selection);
        const source = current.flow;
        const built = rebuildDrafts(current, {
          selection,
          targets: current.targets,
          source,
        });
        return {
          ...current,
          selection,
          config: built.config,
          claudeRetained: built.config.claude ?? current.claudeRetained,
          dshDraft: built.dshDraft,
          dshBaseline: built.dshDraft ? buildDshConfig(built.dshDraft) : null,
          preview: null,
          result: null,
          issue: null,
        };
      });
    },
    [commit],
  );

  const selectModels = useCallback(
    (ids: string[], selected?: boolean) => {
      applySelection((current) => {
        const next = new Set(current.models);
        for (const id of ids) {
          if (selected ?? !next.has(id)) next.add(id);
          else next.delete(id);
        }
        const models = [...next];
        const primary =
          current.primary && models.includes(current.primary)
            ? current.primary
            : (models[0] ?? null);
        return { models, primary };
      });
    },
    [applySelection],
  );

  const setPrimary = useCallback(
    (model: string) => {
      applySelection((current) =>
        current.models.includes(model)
          ? { ...current, primary: model }
          : current,
      );
    },
    [applySelection],
  );

  const toggleTarget = useCallback(
    (agent: AgentId) => {
      const current = snapshotRef.current;
      if (current.phase.kind !== "editing") return;
      const selectable = targetsFor([agent], current.detection).length > 0;
      if (!selectable) return;
      const targets = current.targets.includes(agent)
        ? current.targets.filter((id) => id !== agent)
        : [...current.targets, agent];
      commit((latest) => ({
        ...latest,
        targets,
        claudeRetained: latest.config?.claude ?? latest.claudeRetained,
        preview: null,
        result: null,
        issue: null,
        editableStep: targets.length === 0 ? "agents" : latest.editableStep,
      }));
      void rebindFlow(targets);
    },
    [commit, rebindFlow],
  );

  const goToStep = useCallback(
    (step: EditableStep) => {
      commit((current) => {
        if (current.phase.kind !== "editing") return current;
        if (step === "configure" && current.targets.length === 0)
          return current;
        return { ...current, editableStep: step, preview: null, result: null };
      });
    },
    [commit],
  );

  const setConfig = useCallback(
    (config: ModelConfig) => {
      commit((current) => {
        if (
          current.phase.kind !== "editing" ||
          current.phase.refresh.kind !== "idle"
        )
          return current;
        const manual = new Set(current.claudeManualFields);
        if (current.config?.claude && config.claude) {
          for (const field of [
            "primary",
            "haiku",
            "sonnet",
            "opus",
            "fable",
          ] as const) {
            if (
              JSON.stringify(current.config.claude[field]) !==
              JSON.stringify(config.claude[field])
            )
              manual.add(field);
          }
        }
        const updated = {
          ...current,
          config,
          claudeManualFields: [...manual],
          preview: null,
          result: null,
          issue: null,
        };
        if (!current.flow) return updated;
        const built = rebuildDrafts(updated, {
          selection: current.selection,
          targets: current.targets,
          source: current.flow,
        });
        const merged = {
          ...config,
          ...(built.config.claude ? { claude: built.config.claude } : {}),
        };
        return {
          ...updated,
          config: merged,
          claudeRetained: merged.claude ?? updated.claudeRetained,
        };
      });
    },
    [commit],
  );

  const toggleClaudeExcluded = useCallback(
    (model: string) => {
      commit((current) => {
        if (
          current.phase.kind !== "editing" ||
          !current.flow ||
          !current.selection.models.includes(model)
        )
          return current;
        const excluded = current.claudeExcluded.includes(model)
          ? current.claudeExcluded.filter((id) => id !== model)
          : [...current.claudeExcluded, model];
        const updated = { ...current, claudeExcluded: excluded };
        const built = rebuildDrafts(updated, {
          selection: current.selection,
          targets: current.targets,
          source: current.flow,
        });
        const config = current.config
          ? {
              ...current.config,
              ...(built.config.claude ? { claude: built.config.claude } : {}),
            }
          : built.config;
        return {
          ...updated,
          config,
          claudeRetained: config.claude ?? updated.claudeRetained,
          preview: null,
          result: null,
          issue: null,
        };
      });
    },
    [commit],
  );

  const autoAssignClaude = useCallback(() => {
    commit((current) => {
      if (
        current.phase.kind !== "editing" ||
        current.phase.refresh.kind !== "idle" ||
        !current.flow ||
        !current.config?.claude ||
        !current.targets.includes("claude") ||
        current.draftState.hasLocalDraft ||
        !rankClaudeModels(
          current.selection.models,
          current.flow.model_details ?? [],
          new Set(current.claudeExcluded),
        ).mapping
      )
        return current;

      const updated = {
        ...current,
        // Keep FABLE disabled if it was explicitly or previously disabled.
        claudeManualFields: current.config.claude.fable ? [] : ["fable"],
        claudeAutoPrimaryApproved: true,
      };
      const built = rebuildDrafts(updated, {
        selection: current.selection,
        targets: current.targets,
        source: current.flow,
      });
      const config = { ...current.config, claude: built.config.claude };
      return {
        ...updated,
        config,
        claudeRetained: config.claude ?? null,
        preview: null,
        result: null,
        issue: null,
      };
    });
  }, [commit]);

  const setDshDraft = useCallback(
    (dshDraft: DshDraft) => {
      commit((current) => {
        if (
          current.phase.kind !== "editing" ||
          current.phase.refresh.kind !== "idle"
        )
          return current;
        return {
          ...current,
          dshDraft,
          preview: null,
          result: null,
          issue: null,
        };
      });
    },
    [commit],
  );

  const setDraftState = useCallback(
    (draftState: AgentConfigDraftState) => {
      commit((current) => ({ ...current, draftState }));
    },
    [commit],
  );

  const probeCatalog = useCallback(async () => {
    commit((current) => ({
      ...current,
      catalogProbe: emptyCatalogProbe("checking"),
    }));
    let next: CatalogProbeState;
    try {
      const result = await api.probeAgentCatalog();
      next =
        result.status === "ok"
          ? {
              status: "ok",
              models: result.models ?? [],
              details: result.model_details ?? [],
              update: result.catalog_update ?? null,
            }
          : emptyCatalogProbe("unconfirmed");
    } catch {
      next = emptyCatalogProbe("unconfirmed");
    }
    commit((current) => ({ ...current, catalogProbe: next }));
  }, [api, commit]);

  const adoptCatalogValues = useCallback(
    (modelId: string) => {
      commit((current) => {
        if (current.phase.kind !== "editing" || !current.config) return current;
        const details = current.catalogProbe?.details.find(
          (entry) => entry.id === modelId,
        );
        if (!details) return current;
        // Adopting is explicit: the freshly fetched values overwrite whatever
        // the draft held, and the change still needs a new preview and write.
        return {
          ...current,
          config: adoptModelCapabilities(
            current.config,
            current.targets,
            modelId,
            details,
            current.selection.primary,
          ),
          dshDraft: current.dshDraft
            ? {
                ...current.dshDraft,
                models: current.dshDraft.models.map((model) =>
                  model.id === modelId
                    ? adoptDshModelDraft(model, details)
                    : model,
                ),
              }
            : null,
          preview: null,
          result: null,
          issue: null,
        };
      });
    },
    [commit],
  );

  const generatePreview = useCallback(async () => {
    const current = snapshotRef.current;
    const flow = activeFlowRef.current;
    if (
      current.phase.kind !== "editing" ||
      current.phase.refresh.kind !== "idle" ||
      !flow ||
      !current.flow ||
      !current.config ||
      current.targets.length === 0 ||
      current.selection.models.length === 0 ||
      JSON.stringify([...current.targets].sort()) !==
        JSON.stringify([...current.flowTargets].sort())
    )
      return;
    const targetStates = targetsFor(current.targets, current.detection);
    if (targetStates.length !== current.targets.length) return;
    const dshConfig = current.dshDraft
      ? buildDshConfig(current.dshDraft)
      : null;
    if (
      dshConfig &&
      dshErrorsFor(current.dshDraft, current.detection).length > 0
    )
      return;
    const configError = validateConfigForTargets(
      current.config,
      current.targets,
    );
    if (configError) {
      commit((latest) => ({
        ...latest,
        draftState: { ...latest.draftState, error: configError },
      }));
      return;
    }
    if (current.draftState.error) return;
    if (current.targets.includes("claude") && current.config.claude) {
      const mapping = inspectClaudeMapping(
        current.selection.models,
        current.flow.model_details ?? [],
        current.config.claude,
        new Set(current.claudeManualFields),
        new Set(current.claudeExcluded),
      );
      if (!mapping.valid) return;
    }

    const generation = generationRef.current;
    const modes = Object.fromEntries(
      targetStates.map((target) => [target.agent, target.mode]),
    );
    commit((latest) => ({
      ...latest,
      preview: null,
      result: null,
      issue: null,
      phase: { kind: "preview-loading" },
    }));
    try {
      const preview = await api.previewAgents(
        current.targets,
        flow.id,
        current.flow.catalog_token,
        current.config,
        modes,
        dshConfig,
        current.selection.models,
      );
      if (generation !== generationRef.current) return;
      commit((latest) => ({
        ...latest,
        preview,
        phase: { kind: "previewing" },
      }));
    } catch (error) {
      if (generation !== generationRef.current) return;
      commit((latest) => ({
        ...latest,
        phase: { kind: "editing", refresh: { kind: "idle" } },
        issue: { kind: "operation", code: errorCode(error, "PREVIEW_FAILED") },
      }));
    }
  }, [api, commit]);

  const returnToEditing = useCallback(() => {
    commit((current) => {
      if (current.phase.kind !== "previewing") return current;
      return {
        ...current,
        preview: null,
        result: null,
        issue: null,
        editableStep: "configure",
        phase: { kind: "editing", refresh: { kind: "idle" } },
      };
    });
  }, [commit]);

  const dismissResult = useCallback(() => {
    commit((current) => ({
      ...current,
      result: null,
      preview: null,
      issue: null,
      editableStep: "configure",
      phase: { kind: "editing", refresh: { kind: "idle" } },
    }));
  }, [commit]);

  /**
   * Re-read detection and discovery for the current Agents without discarding
   * the draft. Baselines come from what is on disk, so an unsaved draft stays
   * dirty; when the outside world changed under a dirty draft the wizard blocks
   * until the user keeps or discards it.
   */
  const softReload = useCallback(
    async (options: { afterWrite?: boolean } = {}) => {
      const before = snapshotRef.current;
      if (!before.detection) return;
      const generation = generationRef.current;
      const targets =
        before.targets.length > 0 ? before.targets : [...ALL_AGENT_IDS];
      commit((latest) => ({
        ...latest,
        phase:
          latest.phase.kind === "editing"
            ? { kind: "editing", refresh: { kind: "checking" } }
            : latest.phase,
      }));
      let detected: AgentDetection;
      try {
        const complete = completeAgentDetection(await api.detectAgents());
        if (!complete) throw { code: "AGENT_DETECT_FAILED" };
        detected = complete;
      } catch (error) {
        if (generation !== generationRef.current) return;
        commit((latest) => ({
          ...latest,
          phase: { kind: "editing", refresh: { kind: "idle" } },
          issue: {
            kind: "refresh",
            code: errorCode(error, "AGENT_DETECT_FAILED"),
          },
        }));
        return;
      }
      let discovered: AgentModelsResult;
      try {
        retryPendingFlows(pendingDestroyRef.current);
        discovered = await api.discoverModels(targets);
        if (!discovered.flow_id.trim())
          throw { code: "MODEL_RESPONSE_INVALID" };
      } catch (error) {
        if (generation !== generationRef.current) return;
        commit((latest) => ({
          ...latest,
          phase: { kind: "editing", refresh: { kind: "idle" } },
          issue: {
            kind: "refresh",
            code: errorCode(error, "MODEL_DISCOVERY_FAILED"),
          },
        }));
        return;
      }
      if (generation !== generationRef.current) {
        void api
          .destroyAgentModelFlow(discovered.flow_id)
          .catch(() => undefined);
        return;
      }
      adoptFlow(discovered);
      commit((latest) => {
        const external = createExternalSnapshot(
          latest.targets,
          detected,
          discovered,
        );
        const externalChanged =
          latest.externalBaseline !== null &&
          latest.externalBaseline !== external;
        const baseline = rebuildDrafts(
          { ...latest, config: null, dshDraft: null },
          {
            selection: latest.selection,
            targets: latest.targets,
            source: discovered,
          },
        );
        const draftDirty =
          configIsDirty(latest.config, latest.configBaseline) ||
          dshIsDirty(
            latest.dshDraft ? buildDshConfig(latest.dshDraft) : null,
            latest.dshBaseline,
          );
        const blocked = externalChanged && draftDirty && !options.afterWrite;
        const refreshedDraft = rebuildDrafts(latest, {
          selection: latest.selection,
          targets: latest.targets,
          source: discovered,
        });
        return {
          ...latest,
          detection: detected,
          catalog: latest.catalog ?? discovered,
          flow: discovered,
          flowTargets: [...targets],
          config:
            blocked || !latest.config || !refreshedDraft.config.claude
              ? latest.config
              : { ...latest.config, claude: refreshedDraft.config.claude },
          externalBaseline: external,
          configBaseline: baseline.config,
          dshBaseline: baseline.dshDraft
            ? buildDshConfig(baseline.dshDraft)
            : null,
          initialSelection: options.afterWrite
            ? latest.selection
            : latest.initialSelection,
          phase: blocked
            ? { kind: "blocked-dirty", canExport: false, errorCode: null }
            : { kind: "editing", refresh: { kind: "idle" } },
        };
      });
      probedRef.current = false;
    },
    [api, adoptFlow, commit],
  );

  const write = useCallback(
    async (approvals: WriteApprovals) => {
      const current = snapshotRef.current;
      const flow = activeFlowRef.current;
      const targetStates = targetsFor(current.targets, current.detection);
      if (
        current.phase.kind !== "previewing" ||
        !flow ||
        !current.flow ||
        !current.config ||
        !current.preview ||
        !validatePreviewForTargets(current.preview, targetStates)
      )
        return;
      if (
        !sameApprovals(
          approvals,
          expectedApprovals(current.preview, targetStates),
        )
      ) {
        commit((latest) => ({
          ...latest,
          issue: { kind: "operation", code: "APPROVAL_MISMATCH" },
        }));
        return;
      }
      const generation = generationRef.current;
      const dshConfig = current.dshDraft
        ? buildDshConfig(current.dshDraft)
        : null;
      commit((latest) => ({
        ...latest,
        issue: null,
        phase: { kind: "writing" },
      }));
      try {
        retryPendingFlows(pendingDestroyRef.current);
        const result = await api.writeAgents(
          current.targets,
          flow.id,
          current.flow.catalog_token,
          current.config,
          current.preview.revision_token,
          approvals.managedOverwrite,
          approvals.codexAuthChange,
          approvals.rebuild,
          dshConfig,
          current.selection.models,
        );
        if (generation !== generationRef.current) return;
        commit((latest) => ({
          ...latest,
          result,
          preview: null,
          phase: { kind: "editing", refresh: { kind: "idle" } },
        }));
        // The write moved the baseline; re-read it so the next probe and the
        // dirty state reflect what is now on disk.
        await softReload({ afterWrite: true });
      } catch (error) {
        if (generation !== generationRef.current) return;
        commit((latest) => ({
          ...latest,
          phase: { kind: "previewing" },
          issue: { kind: "operation", code: errorCode(error, "WRITE_FAILED") },
        }));
      }
    },
    [api, commit, softReload],
  );

  const refresh = useCallback(async () => {
    const current = snapshotRef.current;
    if (current.phase.kind !== "editing") return;
    await softReload();
  }, [softReload]);

  const resolveConflict = useCallback(
    (choice: "preserve" | "discard") => {
      commit((current) => {
        if (current.phase.kind !== "blocked-dirty") return current;
        if (choice === "preserve") {
          return {
            ...current,
            phase: { kind: "editing", refresh: { kind: "idle" } },
          };
        }
        const source = current.flow ?? current.catalog;
        const rebuilt = source
          ? rebuildDrafts(current, {
              selection: current.selection,
              targets: current.targets,
              source,
            })
          : { config: current.configBaseline, dshDraft: current.dshDraft };
        return {
          ...current,
          config: rebuilt.config,
          dshDraft: rebuilt.dshDraft,
          preview: null,
          result: null,
          phase: { kind: "editing", refresh: { kind: "idle" } },
        };
      });
    },
    [commit],
  );

  const retryBlockedDraft = useCallback(async () => {
    await softReload();
  }, [softReload]);

  const discardBlockedDraft = useCallback(async () => {
    resolveConflict("discard");
  }, [resolveConflict]);

  const exportConfig = useCallback(async () => {
    const current = snapshotRef.current;
    const flow = activeFlowRef.current;
    if (!flow || !current.config || current.targets.length === 0) return;
    await api.exportAgentModelConfig(current.config, current.targets, flow.id);
  }, [api]);

  const importConfig = useCallback(
    async (file: File) => {
      const current = snapshotRef.current;
      const flow = activeFlowRef.current;
      if (!flow || !current.catalog || current.targets.length === 0) return;
      const content = await file.text();
      const imported = await api.importAgentModelConfig(
        content,
        current.targets,
        flow.id,
      );
      commit((latest) => {
        const models = new Set(latest.selection.models);
        for (const model of Object.keys(imported.opencode?.models ?? {}))
          models.add(model);
        if (imported.codex) models.add(imported.codex.model);
        const available = new Set(latest.catalog?.models ?? []);
        const nextModels = [...models].filter((model) => available.has(model));
        const primary =
          imported.codex?.model ??
          imported.opencode?.default_model ??
          latest.selection.primary ??
          nextModels[0] ??
          null;
        const selection = {
          models: nextModels,
          primary:
            primary && nextModels.includes(primary)
              ? primary
              : (nextModels[0] ?? null),
        };
        const built = rebuildDrafts(
          { ...latest, config: imported, selection },
          {
            selection,
            targets: latest.targets,
            source: latest.flow ?? latest.catalog!,
          },
        );
        return {
          ...latest,
          selection,
          config: imported,
          claudeRetained: imported.claude ?? latest.claudeRetained,
          claudeManualFields: imported.claude
            ? ["primary", "haiku", "sonnet", "opus", "fable"]
            : [],
          dshDraft: built.dshDraft,
          preview: null,
          result: null,
          issue: null,
        };
      });
    },
    [api, commit],
  );

  useEffect(() => {
    if (probedRef.current || !snapshot.catalog) return;
    probedRef.current = true;
    void probeCatalog();
  }, [snapshot.catalog, probeCatalog]);

  const targetStates = useMemo(
    () => targetsFor(snapshot.targets, snapshot.detection),
    [snapshot.targets, snapshot.detection],
  );
  const dshErrors = dshErrorsFor(snapshot.dshDraft, snapshot.detection);
  const dshConfig = snapshot.dshDraft
    ? buildDshConfig(snapshot.dshDraft)
    : null;
  const dirty =
    snapshot.targets.length > 0 ||
    !sameSelection(snapshot.selection, snapshot.initialSelection) ||
    configIsDirty(snapshot.config, snapshot.configBaseline) ||
    dshIsDirty(dshConfig, snapshot.dshBaseline);
  const busy = ["preview-loading", "writing", "reloading"].includes(
    snapshot.phase.kind,
  );
  const operations = panelOperationAvailability(
    snapshot.phase,
    activeFlowRef.current !== null,
  );
  const claudeMapping =
    snapshot.targets.includes("claude") && snapshot.config?.claude
      ? inspectClaudeMapping(
          snapshot.selection.models,
          snapshot.flow?.model_details ?? [],
          snapshot.config.claude,
          new Set(snapshot.claudeManualFields),
          new Set(snapshot.claudeExcluded),
        )
      : null;
  const canAutoAssignClaude = Boolean(
    claudeMapping &&
    operations.edit &&
    !snapshot.draftState.hasLocalDraft &&
    rankClaudeModels(
      snapshot.selection.models,
      snapshot.flow?.model_details ?? [],
      new Set(snapshot.claudeExcluded),
    ).mapping,
  );
  const step: WizardStep = snapshot.result
    ? "result"
    : snapshot.phase.kind === "writing" || snapshot.phase.kind === "reloading"
      ? "write"
      : snapshot.phase.kind === "preview-loading" ||
          snapshot.phase.kind === "previewing"
        ? "preview"
        : snapshot.editableStep;

  useEffect(() => {
    reportDirty(dirty);
  }, [dirty]);

  useEffect(() => () => reportDirty(false), []);

  return {
    phase: snapshot.phase,
    step,
    detection: snapshot.detection,
    credential: snapshot.credential,
    models: snapshot.catalog?.models ?? [],
    details:
      snapshot.flow?.model_details ?? snapshot.catalog?.model_details ?? [],
    selection: snapshot.selection,
    targets: snapshot.targets,
    targetStates,
    config: snapshot.config,
    dshDraft: snapshot.dshDraft,
    dshErrors,
    draftState: snapshot.draftState,
    preview: snapshot.preview,
    result: snapshot.result,
    issue: snapshot.issue,
    dirty,
    busy,
    operations,
    catalogProbe: snapshot.catalogProbe,
    droppedModels: snapshot.droppedModels,
    claudeExcluded: snapshot.claudeExcluded,
    claudeManualFields: snapshot.claudeManualFields,
    claudeMapping,
    canAutoAssignClaude,
    autoAssignClaude,
    toggleClaudeExcluded,
    flow: snapshot.flow,
    toggleModel: (model) => selectModels([model]),
    selectModels,
    setPrimary,
    toggleTarget,
    goToStep,
    setConfig,
    setDshDraft,
    setDraftState,
    probeCatalog,
    adoptCatalogValues,
    generatePreview,
    returnToEditing,
    dismissResult,
    write,
    refresh,
    resolveConflict,
    retryBlockedDraft,
    discardBlockedDraft,
    importConfig,
    exportConfig,
  };
}

export { droppedDshModels, detailsFor };
