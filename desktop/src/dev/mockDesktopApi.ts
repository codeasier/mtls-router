import type { UnlistenFn } from "@tauri-apps/api/event";

import type {
  AgentId,
  DesktopApi,
  ListenConfig,
  IdentitySummary,
  ModelConfig,
  PollSnapshot,
  RouterStatus,
} from "../ipc";
import { FACTORY_LISTEN, validExactLoopbackListen } from "../ipc";
import {
  createWorkbenchLiveHandlers,
  setLiveWorkbenchSessionKey,
} from "./workbenchLive";
import { createWorkbenchMockHandlers } from "./workbenchMock";
import {
  desktopApiEnvFromImportMeta,
  shouldUseLiveWorkbench,
} from "./resolveDesktopApi";
import {
  discoveryFor,
  cleanupPreviewFor,
  dshPreviewFor,
  fixtureDshConfig,
  fixtureModelDetails,
  fixtureModels,
  fixtureAbsentStatus,
  fixtureConfigs,
  fixtureCredentialAbsent,
  fixtureCredentialPresent,
  fixtureDetection,
  fixtureDesktopPaths,
  fixtureUsageFor,
  fixtureHealthOk,
  fixtureOccupant,
  fixtureOwnedStatus,
  initialStatusForMockScenario,
  mockCommandError,
  parseMockScenario,
  previewFor,
  resolveMockScenarioFromLocation,
  snapshotForMockScenario,
  type MockScenario,
  writeResultFor,
} from "./fixtures";

export interface MockDesktopApiOptions {
  scenario?: MockScenario;
  initialStatus?: RouterStatus;
  credentialPresent?: boolean;
}

type PollListener = (snapshot: PollSnapshot) => void;

function noopUnlisten(): UnlistenFn {
  return () => undefined;
}

function existingConfigFor(agents: AgentId[]): Partial<ModelConfig> {
  const existing: Partial<ModelConfig> = { version: 1 };
  for (const agent of agents) {
    if (agent === "claude" && fixtureConfigs.claude.claude) {
      existing.claude = structuredClone(fixtureConfigs.claude.claude);
    }
    if (agent === "opencode" && fixtureConfigs.opencode.opencode) {
      existing.opencode = structuredClone(fixtureConfigs.opencode.opencode);
    }
    if (agent === "codex" && fixtureConfigs.codex.codex) {
      existing.codex = structuredClone(fixtureConfigs.codex.codex);
    }
  }
  return existing;
}

export function createMockDesktopApi(
  options: MockDesktopApiOptions = {},
): DesktopApi {
  const browserMockMarker = "__MTLS_BROWSER_MOCK__";
  const scenario = options.scenario ?? resolveMockScenarioFromLocation();
  let status: RouterStatus = structuredClone(
    options.initialStatus ?? initialStatusForMockScenario(scenario),
  );
  let listenConfig: ListenConfig = {
    listen_addr: FACTORY_LISTEN,
    factory_default: FACTORY_LISTEN,
    overridden: false,
  };
  const liveWorkbench = shouldUseLiveWorkbench(desktopApiEnvFromImportMeta());
  let credential = structuredClone(
    liveWorkbench || options.credentialPresent === false
      ? fixtureCredentialAbsent
      : fixtureCredentialPresent,
  );
  let autostart = true;
  let identity: IdentitySummary = {
    generation: 0,
    phase: "logged_out",
    account: null,
    access_expires_at: null,
    refresh_expires_at: null,
    verification_uri: null,
    short_code: null,
    remote_revocation_pending: false,
    last_error: null,
  };
  let identityTicks = 0;
  let revision = 0;
  let flowCounter = 0;
  const pollListeners = new Set<PollListener>();
  const activeFlows = new Set<string>();
  const workbench = liveWorkbench
    ? createWorkbenchLiveHandlers()
    : createWorkbenchMockHandlers({
        readiness: {
          has_credential: credential.present,
          router_trusted: status.state === "desktop_owned",
          health_ok: status.state === "desktop_owned",
        },
      });

  function currentScenario(): MockScenario {
    if (typeof window !== "undefined") {
      const globalScenario = (
        window as Window & { __MTLS_MOCK_SCENARIO__?: string }
      ).__MTLS_MOCK_SCENARIO__;
      if (globalScenario) return parseMockScenario(globalScenario);
    }
    return scenario;
  }

  function emitPoll() {
    revision += 1;
    const snapshot = snapshotForMockScenario(
      currentScenario(),
      status,
      revision,
    );
    for (const listener of pollListeners) listener(snapshot);
  }

  function nextFlowId(prefix: string): string {
    flowCounter += 1;
    return `${prefix}-${flowCounter}`;
  }

  function assertActiveFlow(flowId: string) {
    if (!activeFlows.has(flowId)) {
      throw mockCommandError("AGENT_FLOW_UNKNOWN");
    }
  }

  return {
    getIdentityStatus: async () => {
      if (identity.phase === "login_pending" && ++identityTicks >= 2)
        identity = {
          ...identity,
          phase: "authenticated",
          account: {
            user_id: "mock-member",
            username: "mock-member",
            organization_id: "mock-org",
          },
          access_expires_at: Math.floor(Date.now() / 1000) + 600,
          refresh_expires_at: Math.floor(Date.now() / 1000) + 30 * 86400,
          verification_uri: null,
          short_code: null,
        };
      return structuredClone(identity);
    },
    connectIdentity: async () => {
      identity = {
        ...identity,
        generation: identity.generation + 1,
        phase: "login_pending",
        account: null,
        access_expires_at: null,
        refresh_expires_at: null,
        verification_uri:
          "https://gateway.codeasier.top/auth/native/verify?transaction=mock",
        short_code: "ABCD-EFGH",
      };
      identityTicks = 0;
      return {
        verification_uri:
          "https://gateway.codeasier.top/auth/native/verify?transaction=mock",
        short_code: "ABCD-EFGH",
        browser_opened: true,
      };
    },
    renewIdentity: async () => structuredClone(identity),
    disconnectIdentity: async () => {
      identity = {
        ...identity,
        generation: identity.generation + 1,
        phase: "logout_pending",
        account: null,
        access_expires_at: null,
        refresh_expires_at: null,
        verification_uri: null,
        short_code: null,
        remote_revocation_pending: true,
      };
      return structuredClone(identity);
    },
    getPollSnapshot: async () => {
      revision += 1;
      return snapshotForMockScenario(currentScenario(), status, revision);
    },
    subscribePollSnapshots: async (listener) => {
      pollListeners.add(listener);
      return () => {
        pollListeners.delete(listener);
      };
    },
    subscribeMainWindowFocused: async () => noopUnlisten(),
    subscribeAgentDraftQuitRequested: async () => noopUnlisten(),
    setWindowVisibility: async () => undefined,
    setAgentDraftDirty: async () => undefined,
    resolveAppQuit: async () => undefined,
    getRouterStatus: async () => structuredClone(status),
    getListenConfig: async () => structuredClone(listenConfig),
    setListenOverride: async (port) => {
      const listen = `127.0.0.1:${port}`;
      if (!validExactLoopbackListen(listen)) {
        throw mockCommandError("INVALID_PARAMS");
      }
      listenConfig = {
        listen_addr: listen,
        factory_default: FACTORY_LISTEN,
        overridden: listen !== FACTORY_LISTEN,
      };
      if (status.listen_addr) status.listen_addr = listen;
      return structuredClone(listenConfig);
    },
    clearListenOverride: async () => {
      listenConfig = {
        listen_addr: FACTORY_LISTEN,
        factory_default: FACTORY_LISTEN,
        overridden: false,
      };
      if (status.listen_addr) status.listen_addr = FACTORY_LISTEN;
      return structuredClone(listenConfig);
    },
    startRouter: async () => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("MANAGER_PROTOCOL_ERROR");
      }
      status = structuredClone(fixtureOwnedStatus);
      emitPoll();
      return structuredClone(status);
    },
    stopRouter: async () => {
      status = structuredClone(fixtureAbsentStatus);
      emitPoll();
      return structuredClone(status);
    },
    inspectRouterOccupant: async () => structuredClone(fixtureOccupant),
    forceTerminateRouterOccupant: async () => ({
      termination: "process_terminated",
      port_state: "released",
    }),
    cancelRouterReleaseObservation: async () => undefined,
    retryRouterHealth: async () => ({
      ...fixtureHealthOk,
      checked_at: new Date().toISOString(),
    }),
    getComponentVersions: async () => ({
      version: "mock-desktop",
      management_protocol: "4",
    }),
    checkForUpdate: async () => ({
      available: true,
      current_version: "0.1.0-mock",
      update: {
        version: "0.2.0-mock",
        notes:
          "简体中文\n\n这是一条用于界面预览的模拟更新说明。\n\nEnglish\n\nMock update for browser-only UX testing.\n",
        published_at: "2026-08-01T00:00:00Z",
      },
    }),
    installUpdate: async () => undefined,
    openGithubReleases: async () => {
      window.open(
        "https://github.com/codeasier/mtls-router/releases",
        "_blank",
        "noopener,noreferrer",
      );
    },
    subscribeUpdateProgress: async () => noopUnlisten(),
    getAppLogs: async () => ({
      records: [
        {
          ts: "2026-10-26T00:00:00.000Z",
          level: "error",
          event: "update.install_failed",
          component: "updater",
          code: "UPDATE_INSTALL_FAILED",
          stage: "install",
          outcome: "failure",
        },
      ],
    }),
    getRouterLogs: async () => ({
      lines: [
        "mock: router ready on 127.0.0.1:19099",
        "mock: no real credentials or agent files are read or written",
      ],
    }),
    collectDiagnostics: async () => ({
      summary: `${browserMockMarker}: diagnostics summary (in-memory only)`,
    }),
    getDiagnosticSnapshot: async () => ({
      schema_version: 1,
      captured_at: "2026-09-03T10:00:00Z",
      classification: "not_started",
      desktop: "0.1.0",
      manager: "0.1.0",
      management_protocol: "4",
      deployment_id: "dev",
      target: "aarch64-apple-darwin",
      health_stale: true,
      summary: "classification=not_started",
    }),
    exportSupportBundle: async () => undefined,
    openLogLocation: async () => undefined,
    detectAgents: async () => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("AGENT_DETECT_IO");
      }
      return structuredClone(fixtureDetection);
    },
    probeAgentCatalog: async () => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("AGENT_MODELS_UNAVAILABLE");
      }
      return {
        status: "ok" as const,
        models: [...fixtureModels],
        model_details: fixtureModelDetails,
        catalog_update: { baseline: "undeterminable" },
      };
    },
    discoverModels: async (agents) => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("AGENT_MODELS_UNAVAILABLE");
      }
      const flowId = nextFlowId(`flow-${agents[0] ?? "all"}`);
      activeFlows.add(flowId);
      return discoveryFor(
        flowId,
        existingConfigFor(agents),
        {},
        {
          dsh: agents.includes("dsh") ? fixtureDshConfig : null,
        },
      );
    },
    renderAgentConfig: async (_agents, flowId, _catalog, modelConfig, dsh) => {
      assertActiveFlow(flowId);
      return {
        model_config: structuredClone(modelConfig),
        fragments: [
          ...previewFor(modelConfig).fragments,
          ...(dsh ? dshPreviewFor(dsh).fragments : []),
        ],
      };
    },
    previewAgents: async (
      agents,
      flowId,
      _catalog,
      modelConfig,
      _modes,
      dsh,
    ) => {
      assertActiveFlow(flowId);
      if (currentScenario() === "preview-stale") {
        throw mockCommandError("AGENT_PREVIEW_REVISION_MISMATCH");
      }
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("AGENT_PREVIEW_FAILED");
      }
      const dshPreview = dsh ? dshPreviewFor(dsh) : null;
      return previewFor(structuredClone(modelConfig), {
        ...(dshPreview ? { fragments: [...dshPreview.fragments] } : {}),
        files: [
          ...agents
            .filter((agent) => agent !== "dsh")
            .map((agent) => ({
              agent,
              mode: "merge" as const,
              path: `/mock/${agent}/config`,
              role: "settings",
              format: agent === "codex" ? "toml" : "json",
              operation: "replace" as const,
              backup_required: true,
            })),
          ...(dshPreview ? dshPreview.files : []),
        ],
      });
    },
    writeAgents: async (
      agents,
      flowId,
      _catalog,
      _modelConfig,
      revisionToken,
    ) => {
      assertActiveFlow(flowId);
      if (currentScenario() === "preview-stale") {
        throw mockCommandError("AGENT_WRITE_REVISION_MISMATCH");
      }
      if (
        currentScenario() === "write-fail" ||
        currentScenario() === "protocol-error"
      ) {
        throw mockCommandError("AGENT_WRITE_FAILED");
      }
      if (revisionToken !== "revision-mock") {
        throw mockCommandError("AGENT_WRITE_REVISION_MISMATCH");
      }
      return writeResultFor(agents, true);
    },
    previewAgentCleanup: async (agent) => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("AGENT_CLEANUP_PREVIEW_FAILED");
      }
      return cleanupPreviewFor(agent);
    },
    writeAgentCleanup: async (agent, revisionToken) => {
      if (currentScenario() === "preview-stale") {
        throw mockCommandError("PREVIEW_STALE");
      }
      if (
        currentScenario() === "write-fail" ||
        currentScenario() === "protocol-error"
      ) {
        throw mockCommandError("AGENT_CLEANUP_WRITE_FAILED");
      }
      if (revisionToken !== `cleanup-revision-${agent}`) {
        throw mockCommandError("PREVIEW_STALE");
      }
      return writeResultFor([agent], true);
    },
    destroyAgentModelFlow: async (flowId) => {
      activeFlows.delete(flowId);
    },
    importAgentModelConfig: async (content) => {
      const parsed = JSON.parse(content) as ModelConfig;
      if (!parsed || parsed.version !== 1) {
        throw mockCommandError("AGENT_MODEL_CONFIG_INVALID");
      }
      return parsed;
    },
    exportAgentModelConfig: async (modelConfig) =>
      JSON.stringify(modelConfig, null, 2),
    getCredential: async () => {
      if (liveWorkbench) {
        const ready = await workbench.getReadiness();
        return {
          present: ready.has_credential,
          fingerprint: ready.has_credential ? "LIVE" : "",
          saved_at: ready.has_credential ? new Date().toISOString() : null,
        };
      }
      return structuredClone(credential);
    },
    saveCredential: async (apiKey) => {
      if (!apiKey.trim()) {
        throw mockCommandError("CREDENTIAL_INVALID");
      }
      if (liveWorkbench) setLiveWorkbenchSessionKey(apiKey);
      credential = {
        present: true,
        fingerprint: "MOCK",
        saved_at: new Date().toISOString(),
      };
      if (liveWorkbench) {
        await workbench.refreshCatalogs();
      }
      return structuredClone(credential);
    },
    deleteCredential: async () => {
      if (liveWorkbench) setLiveWorkbenchSessionKey("");
      credential = structuredClone(fixtureCredentialAbsent);
      if (liveWorkbench) {
        await workbench.refreshCatalogs();
      }
      return structuredClone(credential);
    },
    getAPIKeyUsage: async (period) => {
      if (currentScenario() === "protocol-error") {
        throw mockCommandError("USAGE_UNAVAILABLE");
      }
      if (!credential.present) {
        throw mockCommandError("CREDENTIAL_NOT_FOUND");
      }
      return fixtureUsageFor(period);
    },
    getAutostart: async () => ({ enabled: autostart }),
    setAutostart: async (enabled) => {
      autostart = enabled;
      return enabled;
    },
    setNativeLanguage: async () => undefined,
    getDesktopPaths: async () => structuredClone(fixtureDesktopPaths),
    prepareForUninstall: async () => undefined,
    getWorkbenchReadiness: workbench.getReadiness,
    refreshWorkbenchCatalogs: workbench.refreshCatalogs,
    listWorkbench: workbench.list,
    createWorkbenchConversation: workbench.create,
    selectWorkbenchConversation: workbench.select,
    deleteWorkbenchConversation: workbench.remove,
    setWorkbenchOptions: workbench.setOptions,
    pickWorkbenchReference: workbench.pickReference,
    importWorkbenchBytes: workbench.importBytes,
    quoteWorkbenchAsset: workbench.quoteAsset,
    sendWorkbench: workbench.send,
    regenerateWorkbench: workbench.regenerate,
    cancelWorkbench: workbench.cancel,
    saveWorkbenchAsset: workbench.saveAsset,
    rebuildWorkbench: workbench.rebuild,
    subscribeWorkbenchChatDelta: workbench.subscribeChatDelta,
    subscribeWorkbenchPhase: workbench.subscribePhase,
    subscribeWorkbenchImageStatus: workbench.subscribeImageStatus,
    subscribeWorkbenchOperationDone: workbench.subscribeDone,
  };
}

/** Test/helper: force the in-memory scenario used by an existing mock API. */
export function setMockScenario(next: MockScenario): void {
  if (typeof window !== "undefined") {
    (
      window as Window & { __MTLS_MOCK_SCENARIO__?: string }
    ).__MTLS_MOCK_SCENARIO__ = next;
  }
}
