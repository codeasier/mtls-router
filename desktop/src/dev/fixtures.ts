import type {
  AgentCatalogProbeResult,
  AgentDetection,
  AgentCleanupPreview,
  AgentFileEffect,
  AgentFragment,
  AgentId,
  AgentModelsResult,
  AgentPreview,
  AgentWriteResult,
  APIKeyUsage,
  APIKeyUsagePeriod,
  CatalogUpdate,
  CredentialSummary,
  DesktopPaths,
  DshConfig,
  DshState,
  ModelConfig,
  ModelDetails,
  OccupantInspection,
  PollSnapshot,
  RouterHealth,
  RouterStatus,
  SharedAgentId,
} from "../ipc";

export type MockScenario =
  | "success"
  | "protocol-error"
  | "preview-stale"
  | "write-fail"
  | "router-occupied"
  | "router-stale"
  | "router-unavailable"
  | "router-reinstall"
  | "router-reoccupied";

export const MOCK_SCENARIOS: readonly MockScenario[] = [
  "success",
  "protocol-error",
  "preview-stale",
  "write-fail",
  "router-occupied",
  "router-stale",
  "router-unavailable",
  "router-reinstall",
  "router-reoccupied",
] as const;

export const fixtureDshState: DshState = {
  home: "/mock/.dsh",
  credentials_path: "/mock/.dsh/.credentials.yaml",
  home_patch_path: "/mock/.dsh/cordis.patch.yml",
  home_patch_overrides: false,
  profiles: [
    {
      name: "desktop",
      patch_path: "/mock/.dsh/profiles/desktop/cordis.patch.yml",
      exists: true,
      writable: true,
      configured: true,
      invalid: false,
    },
    {
      name: "headless",
      patch_path: "/mock/.dsh/profiles/headless/cordis.patch.yml",
      exists: true,
      writable: true,
      configured: false,
      invalid: false,
    },
    {
      name: "broken",
      patch_path: "/mock/.dsh/profiles/broken/cordis.patch.yml",
      exists: true,
      writable: true,
      configured: false,
      invalid: true,
      reasons: ["unsupported_structure"],
    },
  ],
};

/** Detection where the home patch overrides `llm-pi-ai`, so dsh refuses edits. */
export const fixtureDshStateRefused: DshState = {
  ...fixtureDshState,
  home_patch_overrides: true,
};

export const fixtureDetection: AgentDetection = {
  agents: [
    ...(["claude", "opencode", "codex"] as const).map((agent) => ({
      agent: agent as AgentId,
      name: agent,
      detected: true,
      command: `/mock/bin/${agent}`,
      path: `/mock/${agent}/config`,
      format: agent === "codex" ? "toml" : "json",
      exists: true,
      writable: true,
      configured: true,
      invalid: false,
      recovery: { eligible: false, files: [] },
      cleanup: { managed: true, available: true, reason: null },
    })),
    {
      agent: "dsh" as AgentId,
      name: "dsh",
      detected: true,
      command: "",
      path: "/mock/.dsh",
      auth_path: "/mock/.dsh/.credentials.yaml",
      format: "yaml",
      exists: true,
      writable: true,
      configured: true,
      invalid: false,
      recovery: { eligible: false, files: [] },
      cleanup: { managed: true, available: true, reason: null },
      dsh: structuredClone(fixtureDshState),
    },
  ],
};

export const fixtureDshConfig: DshConfig = {
  profiles: ["desktop", "headless"],
  api_key_env: "CODEASIER_ROUTER_API_KEY",
  models: [
    {
      id: "mock-claude",
      context_window: 200000,
      max_tokens: 8192,
      input: ["text", "image"],
    },
  ],
};

/**
 * Capability details for the mock catalog. The second model deliberately has no
 * details so the wizard can exercise the "unknown capability" path.
 */
export const fixtureModelDetails: ModelDetails[] = [
  {
    id: "mock-claude",
    context_window: 200000,
    max_output: 8192,
    vision: true,
    tools: true,
    reasoning: true,
    protocols: ["openai-responses", "anthropic-messages"],
    recommended_protocol: "openai-responses",
    capability_score: 76,
  },
  {
    id: "mock-opencode",
  },
];

export const fixtureConfigs: Record<SharedAgentId, ModelConfig> = {
  claude: {
    version: 1,
    claude: {
      primary: { model: "mock-claude" },
      haiku: { inherit_primary: true },
      sonnet: { inherit_primary: true },
      opus: { inherit_primary: true },
    },
  },
  opencode: {
    version: 1,
    opencode: { default_model: "mock-opencode", models: {} },
  },
  codex: { version: 1, codex: { model: "mock-codex" } },
};

export const fixtureModels = [
  "mock-claude",
  "mock-opencode",
  "mock-codex",
  "preset-claude",
] as const;

export const fixtureCredentialPresent: CredentialSummary = {
  present: true,
  fingerprint: "MOCK",
  saved_at: "2026-07-29T00:00:00Z",
};

export const fixtureCredentialAbsent: CredentialSummary = {
  present: false,
  fingerprint: "",
  saved_at: null,
};

export function fixtureUsageFor(period: APIKeyUsagePeriod): APIKeyUsage {
  return {
    period,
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
    quotas: [
      {
        provider: "*",
        period: "week",
        used: 1.25,
        limit: 100,
        unit: "usd",
        resets_at: "2026-09-01T00:00:00Z",
      },
    ],
    by_model: [
      {
        model: "claude-sonnet",
        requests: 12,
        prompt_tokens: 1000,
        completion_tokens: 200,
        cost: 1.25,
      },
    ],
  };
}

export const fixtureDesktopPaths: DesktopPaths = {
  data_dir: "/mock/app-data",
  log_directory: "/mock/app-data/mtls-router-logs",
  credentials_path: "/mock/app-data/credentials.json",
  can_prepare_for_uninstall: true,
};

export const fixtureAbsentStatus: RouterStatus = { state: "absent" };

export const fixtureOwnedStatus: RouterStatus = {
  state: "desktop_owned",
  owner: "desktop",
  listen_addr: "127.0.0.1:19099",
  pid: 19099,
};

export const fixtureOccupiedStatus: RouterStatus = {
  state: "unknown_occupant",
  listen_addr: "127.0.0.1:19099",
};

export const fixtureHealthOk: RouterHealth = {
  status: "ok",
  checked_at: "2026-07-29T00:00:00Z",
};

export const fixtureOccupant: OccupantInspection = {
  pid: 4242,
  verification_mode: "verified_identity",
  process_name: "mock-server",
  executable: "/mock/bin/mock-server",
  listen_addr: "127.0.0.1:19099",
  recovery: { action: "force_terminate" },
  confirmation_token: "mock-token",
  expires_at: "2026-07-29T12:00:30Z",
};

export function discoveryFor(
  flowId: string,
  existing: Partial<ModelConfig> = {},
  preset: Partial<ModelConfig> = {},
  options: {
    dsh?: DshConfig | null;
    details?: ModelDetails[];
    catalogUpdate?: CatalogUpdate;
  } = {},
): AgentModelsResult {
  return {
    flow_id: flowId,
    models: [...fixtureModels],
    model_details: options.details ?? fixtureModelDetails,
    ...(options.catalogUpdate ? { catalog_update: options.catalogUpdate } : {}),
    catalog_token: `catalog-${flowId}`,
    router_base_url: "http://127.0.0.1:19099",
    api_base_url: "http://127.0.0.1:19099/v1",
    existing: {
      model_config: { version: 1, ...existing },
      unavailable_models: {},
      drifted_agents: [],
      dsh: options.dsh
        ? {
            profiles: options.dsh.profiles,
            api_key_env: options.dsh.api_key_env,
            routes: [
              {
                route_key: dshRouteFor(options.dsh.models[0]?.id ?? "")
                  .route_key,
                api: dshRouteFor(options.dsh.models[0]?.id ?? "").api,
                models: options.dsh.models,
              },
            ],
          }
        : null,
    },
    preset: {
      model_config: { version: 1, ...preset },
      unavailable_agents: {},
    },
  };
}

function dshRouteFor(modelId: string): { route_key: string; api: string } {
  if (modelId.includes("gemini")) {
    return { route_key: "cRouterGemini", api: "google-generative-ai" };
  }
  if (modelId.includes("claude")) {
    return { route_key: "cRouterMsg", api: "anthropic-messages" };
  }
  return { route_key: "cRouterChat", api: "openai-completions" };
}

/** dsh preview fragments and file effects for the browser mock. */
export function dshPreviewFor(dsh: DshConfig): {
  fragments: AgentFragment[];
  files: AgentFileEffect[];
} {
  const routes = new Map<string, { api: string; models: typeof dsh.models }>();
  for (const model of dsh.models) {
    const route = dshRouteFor(model.id);
    const entry = routes.get(route.route_key) ?? { api: route.api, models: [] };
    entry.models.push(model);
    routes.set(route.route_key, entry);
  }
  const fragments: AgentFragment[] = [
    ...dsh.profiles.map((profile) => ({
      agent: "dsh" as AgentId,
      role: "config",
      path: `/mock/.dsh/profiles/${profile}/cordis.patch.yml`,
      format: "yaml",
      content: [
        "- id: llm-pi-ai",
        "  config:",
        "    providers:",
        ...[...routes.entries()].flatMap(([routeKey, route]) => [
          `      ${routeKey}:`,
          `        api: ${route.api}`,
          `        apiKeyEnv: ${dsh.api_key_env}`,
          `        baseURL: http://127.0.0.1:19099/v1`,
          "        models:",
          ...route.models.map(
            (model) =>
              `          - id: ${model.id}\n            contextWindow: ${model.context_window}\n            maxTokens: ${model.max_tokens}`,
          ),
        ]),
      ].join("\n"),
    })),
    {
      agent: "dsh" as AgentId,
      role: "auth",
      path: "/mock/.dsh/.credentials.yaml",
      format: "yaml",
      content: `version: 1\nrefs:\n  ${dsh.api_key_env}: "<redacted>"\n`,
    },
  ];
  const files: AgentFileEffect[] = fragments.map((fragment) => ({
    agent: "dsh" as AgentId,
    mode: "merge" as const,
    path: fragment.path,
    role: fragment.role,
    format: "yaml",
    operation: "replace" as const,
    backup_required: true,
    backup_pattern: "*.bak",
    ...(fragment.role === "auth" ? { backup_sensitive: true } : {}),
    preserves: ["other routes", "comments", "records"],
  }));
  return { fragments, files };
}

export function previewFor(
  config: ModelConfig,
  overrides: Partial<AgentPreview> = {},
): AgentPreview {
  return {
    revision_token: "revision-mock",
    model_config: config,
    fragments: [
      {
        agent: "claude",
        role: "settings",
        path: "/mock/claude/config",
        format: "json",
        content: '{"env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:19099"}}',
      },
    ],
    files: [
      {
        agent: "claude",
        mode: "merge",
        path: "/mock/claude/config",
        role: "settings",
        format: "json",
        operation: "replace",
        backup_required: true,
        backup_pattern: "*.bak",
      },
    ],
    managed_config_drift: false,
    drifted_agents: [],
    managed_collisions: [],
    requires_codex_auth_approval: false,
    ...overrides,
  };
}

export function writeResultFor(
  agents: AgentId[],
  success = true,
): AgentWriteResult {
  return {
    transaction_id: "tx-mock",
    agents: agents.map((agent) =>
      success
        ? {
            agent,
            success: true,
            changed: [`/mock/${agent}/config`],
            backups: [`/mock/${agent}/config.bak`],
          }
        : {
            agent,
            success: false,
            error_code: "AGENT_WRITE_FAILED",
          },
    ),
  };
}

export function cleanupPreviewFor(agent: AgentId): AgentCleanupPreview {
  return {
    revision_token: `cleanup-revision-${agent}`,
    agent,
    files: [
      {
        path: `/mock/${agent}/config`,
        role: "config",
        format: agent === "codex" ? "toml" : agent === "dsh" ? "yaml" : "json",
        operation: "replace",
        backup_required: true,
        backup_sensitive: true,
        backup_pattern: `/mock/${agent}/config.bak.*`,
      },
    ],
    removed_paths: ["provider.mtls-router"],
    managed_config_drift: false,
    state_backup: {
      path: "/mock/app-data/agent-model-state.json.bak.*",
      role: "manager_state_backup",
      format: "json",
      operation: "backup",
      backup_sensitive: false,
    },
  };
}

export function initialStatusForMockScenario(
  scenario: MockScenario,
): RouterStatus {
  if (scenario === "router-occupied" || scenario === "router-reoccupied") {
    return structuredClone(fixtureOccupiedStatus);
  }
  if (scenario === "router-stale") {
    return structuredClone(fixtureOwnedStatus);
  }
  return structuredClone(fixtureAbsentStatus);
}

export function snapshotForMockScenario(
  scenario: MockScenario,
  status: RouterStatus,
  revision: number,
): PollSnapshot {
  switch (scenario) {
    case "router-unavailable":
      return { revision, status_error: { code: "OPERATION_TIMEOUT" } };
    case "router-reinstall":
      return { revision, status_error: { code: "SIDECAR_MISSING" } };
    case "router-occupied":
      return pollSnapshotFor(fixtureOccupiedStatus, revision);
    case "router-reoccupied":
      return {
        ...pollSnapshotFor(fixtureOccupiedStatus, revision),
        release_observation: { state: "reoccupied" },
      };
    case "router-stale":
      return {
        ...pollSnapshotFor(fixtureOwnedStatus, revision),
        health: {
          status: "ok",
          checked_at: new Date(Date.now() - 31_000).toISOString(),
        },
      };
    default:
      return pollSnapshotFor(status, revision);
  }
}

export function pollSnapshotFor(
  status: RouterStatus,
  revision: number,
): PollSnapshot {
  const healthy =
    status.state === "desktop_owned" ||
    status.state === "external_compatible" ||
    status.state === "degraded";
  return {
    revision,
    status,
    health: healthy
      ? {
          status: status.state === "degraded" ? "degraded" : "ok",
          checked_at: new Date().toISOString(),
        }
      : undefined,
  };
}

export function parseMockScenario(
  raw: string | null | undefined,
): MockScenario {
  if (raw && (MOCK_SCENARIOS as readonly string[]).includes(raw)) {
    return raw as MockScenario;
  }
  return "success";
}

export function resolveMockScenarioFromLocation(
  search = typeof window !== "undefined" ? window.location.search : "",
): MockScenario {
  try {
    const params = new URLSearchParams(search);
    return parseMockScenario(params.get("mockScenario"));
  } catch {
    return "success";
  }
}

/**
 * Read-only catalog probe scenarios for the dev mock, selected with
 * `?mockProbe=`. They mirror every state the real probe can report so manual
 * acceptance can exercise each one without a router.
 */
export type MockProbeScenario =
  | "ok"
  | "drift"
  | "missing"
  | "added"
  | "no-details"
  | "no-credential"
  | "router-unreachable"
  | "no-baseline"
  | "corrupt-baseline";

export const MOCK_PROBE_SCENARIOS: readonly MockProbeScenario[] = [
  "ok",
  "drift",
  "missing",
  "added",
  "no-details",
  "no-credential",
  "router-unreachable",
  "no-baseline",
  "corrupt-baseline",
] as const;

export function parseMockProbeScenario(
  raw: string | null | undefined,
): MockProbeScenario {
  if (raw && (MOCK_PROBE_SCENARIOS as readonly string[]).includes(raw)) {
    return raw as MockProbeScenario;
  }
  return "ok";
}

export function resolveMockProbeScenarioFromLocation(
  search = typeof window !== "undefined" ? window.location.search : "",
): MockProbeScenario {
  try {
    const params = new URLSearchParams(search);
    return parseMockProbeScenario(params.get("mockProbe"));
  } catch {
    return "ok";
  }
}

export function probeResultForScenario(
  scenario: MockProbeScenario,
): AgentCatalogProbeResult {
  const models = [...fixtureModels];
  const details = fixtureModelDetails;
  switch (scenario) {
    case "no-credential":
    case "router-unreachable":
      return { status: "unconfirmed" };
    case "no-baseline":
      return {
        status: "ok",
        models,
        model_details: details,
        catalog_update: { baseline: "missing" },
      };
    case "corrupt-baseline":
      return {
        status: "ok",
        models,
        model_details: details,
        catalog_update: { baseline: "undeterminable" },
      };
    case "drift":
      return {
        status: "ok",
        models,
        model_details: details.map((detail) =>
          detail.id === "mock-claude"
            ? { ...detail, context_window: 400000, max_output: 16384 }
            : detail,
        ),
        catalog_update: {
          baseline: "present",
          drifted: [
            { id: "mock-claude", fields: ["context_window", "max_output"] },
          ],
        },
      };
    case "missing":
      return {
        status: "ok",
        models: models.filter((id) => id !== "mock-claude"),
        model_details: details.filter((detail) => detail.id !== "mock-claude"),
        catalog_update: { baseline: "present", missing: ["mock-claude"] },
      };
    case "added":
      return {
        status: "ok",
        models: [...models, "mock-new"],
        model_details: [...details, { id: "mock-new" }],
        catalog_update: { baseline: "present", added: ["mock-new"] },
      };
    case "no-details":
      return {
        status: "ok",
        models,
        model_details: [],
        catalog_update: { baseline: "present" },
      };
    default:
      return {
        status: "ok",
        models,
        model_details: details,
        catalog_update: { baseline: "present" },
      };
  }
}

export function mockCommandError(
  code: string,
  message = "mock diagnostic only",
): { code: string; message: string } {
  return { code, message };
}
