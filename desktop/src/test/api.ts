import { vi } from "vitest";

import { createWorkbenchMockHandlers } from "../dev/workbenchMock";
import {
  FACTORY_LISTEN,
  type AgentId,
  type DesktopApi,
  type PollSnapshot,
} from "../ipc";

export function createMockApi(overrides: Partial<DesktopApi> = {}): DesktopApi {
  const workbench = createWorkbenchMockHandlers();
  const api: DesktopApi = {
    getPollSnapshot: vi.fn(),
    subscribePollSnapshots: vi.fn().mockResolvedValue(() => undefined),
    subscribeMainWindowFocused: vi.fn().mockResolvedValue(() => undefined),
    subscribeAgentDraftQuitRequested: vi
      .fn()
      .mockResolvedValue(() => undefined),
    setWindowVisibility: vi.fn().mockResolvedValue(undefined),
    setAgentDraftDirty: vi.fn().mockResolvedValue(undefined),
    resolveAppQuit: vi.fn().mockResolvedValue(undefined),
    getRouterStatus: vi.fn().mockResolvedValue({ state: "absent" }),
    getListenConfig: vi.fn().mockResolvedValue({
      listen_addr: FACTORY_LISTEN,
      factory_default: FACTORY_LISTEN,
      overridden: false,
    }),
    setListenOverride: vi.fn().mockResolvedValue({
      listen_addr: "127.0.0.1:19100",
      factory_default: FACTORY_LISTEN,
      overridden: true,
    }),
    clearListenOverride: vi.fn().mockResolvedValue({
      listen_addr: FACTORY_LISTEN,
      factory_default: FACTORY_LISTEN,
      overridden: false,
    }),
    startRouter: vi.fn().mockResolvedValue({
      state: "desktop_owned",
      owner: "desktop",
      listen_addr: "127.0.0.1:19099",
    }),
    stopRouter: vi.fn().mockResolvedValue({ state: "absent" }),
    inspectRouterOccupant: vi.fn().mockResolvedValue({
      pid: 4242,
      verification_mode: "verified_identity",
      process_name: "example-server",
      executable: "/usr/local/bin/example-server",
      listen_addr: "127.0.0.1:19099",
      recovery: { action: "force_terminate" },
      confirmation_token: "opaque-token",
      expires_at: "2026-07-18T12:00:30Z",
    }),
    forceTerminateRouterOccupant: vi.fn().mockResolvedValue({
      termination: "process_terminated",
      port_state: "released",
    }),
    cancelRouterReleaseObservation: vi.fn().mockResolvedValue(undefined),
    retryRouterHealth: vi.fn().mockResolvedValue({
      status: "ok",
      checked_at: new Date().toISOString(),
    }),
    getComponentVersions: vi.fn().mockResolvedValue({
      version: "desktop-v1",
      management_protocol: "4",
    }),
    checkForUpdate: vi.fn().mockResolvedValue({
      available: false,
      current_version: "desktop-v1",
    }),
    installUpdate: vi.fn().mockResolvedValue(undefined),
    subscribeUpdateProgress: vi.fn().mockResolvedValue(() => undefined),
    getRouterLogs: vi.fn().mockResolvedValue({ lines: [] }),
    getAppLogs: vi.fn().mockResolvedValue({ records: [] }),
    collectDiagnostics: vi.fn().mockResolvedValue({ summary: "safe summary" }),
    getDiagnosticSnapshot: vi.fn().mockResolvedValue({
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
    exportSupportBundle: vi.fn().mockResolvedValue(undefined),
    openGithubReleases: vi.fn().mockResolvedValue(undefined),
    openLogLocation: vi.fn().mockResolvedValue(undefined),
    detectAgents: vi.fn().mockResolvedValue({ agents: [] }),
    discoverModels: vi.fn().mockResolvedValue({
      flow_id: "flow",
      models: ["model-a"],
      catalog_token: "catalog",
      router_base_url: "http://127.0.0.1:19099",
      api_base_url: "http://127.0.0.1:19099/v1",
      existing: {
        model_config: {},
        unavailable_models: {},
        drifted_agents: [],
      },
      preset: { model_config: {}, unavailable_agents: {} },
    }),
    probeAgentCatalog: vi.fn().mockResolvedValue({ status: "unconfirmed" }),
    renderAgentConfig: vi
      .fn()
      .mockResolvedValue({ model_config: { version: 1 }, fragments: [] }),
    previewAgents: vi.fn().mockResolvedValue({
      revision_token: "revision",
      model_config: { version: 1 },
      fragments: [],
      files: [],
      managed_config_drift: false,
      drifted_agents: [],
      managed_collisions: [],
      requires_codex_auth_approval: false,
    }),
    writeAgents: vi.fn().mockResolvedValue({
      transaction_id: "transaction",
      agents: [],
    }),
    previewAgentCleanup: vi.fn().mockImplementation(async (agent: AgentId) => ({
      revision_token: `cleanup-revision-${agent}`,
      agent,
      files: [],
      removed_paths: [],
      managed_config_drift: false,
    })),
    writeAgentCleanup: vi.fn().mockImplementation(async (agent: AgentId) => ({
      transaction_id: "cleanup-transaction",
      agents: [{ agent, success: true }],
    })),
    destroyAgentModelFlow: vi.fn().mockResolvedValue(undefined),
    importAgentModelConfig: vi
      .fn()
      .mockImplementation(async (content: string) => JSON.parse(content)),
    exportAgentModelConfig: vi
      .fn()
      .mockImplementation(async (config) => JSON.stringify(config, null, 2)),
    getCredential: vi.fn().mockResolvedValue({
      present: true,
      fingerprint: "ABCD",
      saved_at: "2026-07-26T00:00:00Z",
    }),
    saveCredential: vi.fn().mockResolvedValue({
      present: true,
      fingerprint: "ABCD",
      saved_at: "2026-07-26T00:00:00Z",
    }),
    deleteCredential: vi.fn().mockResolvedValue({
      present: false,
      fingerprint: "",
      saved_at: null,
    }),
    getAPIKeyUsage: vi.fn().mockResolvedValue({
      period: "7d",
      as_of: "2026-08-28T00:00:00Z",
      summary: {
        requests: 12,
        prompt_tokens: 1000,
        completion_tokens: 200,
        cost: 1.25,
      },
      quota: {
        used: 1.25,
        limit: 100,
        unit: "usd",
        resets_at: "2026-09-01T00:00:00Z",
      },
      by_model: [
        {
          model: "claude-sonnet",
          requests: 12,
          prompt_tokens: 1000,
          completion_tokens: 200,
          cost: 1.25,
        },
      ],
    }),
    getAutostart: vi.fn().mockResolvedValue({ enabled: true }),
    setAutostart: vi
      .fn()
      .mockImplementation(async (enabled: boolean) => enabled),
    setNativeLanguage: vi.fn().mockResolvedValue(undefined),
    getDesktopPaths: vi.fn().mockResolvedValue({
      data_dir: "/safe/app-data",
      log_directory: "/safe/app-data/mtls-router-logs",
      credentials_path: "/safe/app-data/credentials.json",
      can_prepare_for_uninstall: true,
    }),
    prepareForUninstall: vi.fn().mockResolvedValue(undefined),
    getWorkbenchReadiness: vi.fn(workbench.getReadiness),
    refreshWorkbenchCatalogs: vi.fn(workbench.refreshCatalogs),
    listWorkbench: vi.fn(workbench.list),
    createWorkbenchConversation: vi.fn(workbench.create),
    selectWorkbenchConversation: vi.fn(workbench.select),
    deleteWorkbenchConversation: vi.fn(workbench.remove),
    setWorkbenchOptions: vi.fn(workbench.setOptions),
    pickWorkbenchReference: vi.fn(workbench.pickReference),
    importWorkbenchBytes: vi.fn(workbench.importBytes),
    quoteWorkbenchAsset: vi.fn(workbench.quoteAsset),
    sendWorkbench: vi.fn(workbench.send),
    regenerateWorkbench: vi.fn(workbench.regenerate),
    cancelWorkbench: vi.fn(workbench.cancel),
    saveWorkbenchAsset: vi.fn(workbench.saveAsset),
    rebuildWorkbench: vi.fn(workbench.rebuild),
    subscribeWorkbenchChatDelta: vi.fn(workbench.subscribeChatDelta),
    subscribeWorkbenchPhase: vi.fn(workbench.subscribePhase),
    subscribeWorkbenchImageStatus: vi.fn(workbench.subscribeImageStatus),
    subscribeWorkbenchOperationDone: vi.fn(workbench.subscribeDone),
    ...overrides,
  };

  if (!overrides.getPollSnapshot) {
    let revision = 0;
    api.getPollSnapshot = vi.fn(async (): Promise<PollSnapshot> => {
      const status = await api.getRouterStatus();
      return {
        revision: ++revision,
        status,
        health:
          status.state === "desktop_owned" ||
          status.state === "external_compatible" ||
          status.state === "degraded"
            ? await api.retryRouterHealth()
            : undefined,
      };
    });
  }

  return api;
}
