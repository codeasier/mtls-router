import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type {
  AgentDetection,
  AgentId,
  AgentModelsResult,
  AgentPreview,
  DesktopApi,
  DshConfig,
  ModelConfig,
} from "./ipc";
import { createMockApi } from "./test/api";
import { renderWithI18n } from "./test/render";
import { AgentPanel } from "./AgentPanel";
import { useAgentPanelController } from "./useAgentPanelController";

const detection: AgentDetection = {
  agents: [
    ...(["claude", "opencode", "codex"] as const).map((agent) => ({
      agent: agent as AgentId,
      name: agent,
      detected: true,
      command: `/safe/bin/${agent}`,
      path: `/safe/${agent}/config`,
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
      path: "/safe/.dsh",
      auth_path: "/safe/.dsh/.credentials.yaml",
      format: "yaml",
      exists: true,
      writable: true,
      configured: false,
      invalid: false,
      recovery: { eligible: false, files: [] },
      cleanup: { managed: false, available: false, reason: "not_managed" },
      dsh: {
        home: "/safe/.dsh",
        credentials_path: "/safe/.dsh/.credentials.yaml",
        home_patch_path: "/safe/.dsh/cordis.patch.yml",
        home_patch_overrides: false,
        profiles: [
          {
            name: "desktop",
            patch_path: "/safe/.dsh/profiles/desktop/cordis.patch.yml",
            exists: true,
            writable: true,
            configured: false,
            invalid: false,
          },
          {
            name: "headless",
            patch_path: "/safe/.dsh/profiles/headless/cordis.patch.yml",
            exists: true,
            writable: true,
            configured: false,
            invalid: false,
          },
        ],
      },
    },
  ],
};

const appliedRoute: DshConfig = {
  profiles: ["desktop"],
  route_key: "codeasier-router",
  api_key_env: "CODEASIER_ROUTER_API_KEY",
  api: "openai-responses",
  models: [
    {
      id: "model-a",
      context_window: 1000,
      max_tokens: 100,
      input: ["text"],
    },
  ],
};

function discoveryFor(
  flowId: string,
  options: { dsh?: DshConfig | null } = {},
): AgentModelsResult {
  return {
    flow_id: flowId,
    models: ["model-a"],
    model_details: [
      { id: "model-a", context_window: 1000, max_output: 100, vision: true },
    ],
    catalog_token: `catalog-${flowId}`,
    router_base_url: "http://127.0.0.1:19099",
    api_base_url: "http://127.0.0.1:19099/v1",
    existing: {
      model_config: { version: 1 },
      unavailable_models: {},
      drifted_agents: [],
      dsh: options.dsh ?? null,
    },
    preset: { model_config: { version: 1 }, unavailable_agents: {} },
  };
}

function previewFor(config: ModelConfig): AgentPreview {
  return {
    revision_token: "revision",
    model_config: config,
    fragments: [],
    files: [],
    managed_config_drift: false,
    drifted_agents: [],
    managed_collisions: [],
    requires_codex_auth_approval: false,
  };
}

function readyApi(overrides: Partial<DesktopApi> = {}) {
  return createMockApi({
    detectAgents: vi.fn().mockResolvedValue(detection),
    discoverModels: vi.fn().mockResolvedValue(discoveryFor("flow-dsh")),
    previewAgents: vi
      .fn()
      .mockImplementation(async (_a, _f, _c, config: ModelConfig) =>
        previewFor(config),
      ),
    writeAgents: vi.fn().mockResolvedValue({
      transaction_id: "tx",
      agents: [{ agent: "dsh", success: true }],
    }),
    ...overrides,
  });
}

function Harness({
  api,
  target = "dsh",
}: {
  api: DesktopApi;
  target?: AgentId;
}) {
  const controller = useAgentPanelController({
    api,
    target,
    onDirtyChange: () => undefined,
  });
  return (
    <>
      <output data-testid="phase">{controller.phase.kind}</output>
      <output data-testid="dirty">{String(controller.dirty)}</output>
      <output data-testid="operations">
        {JSON.stringify(controller.operations)}
      </output>
      <output data-testid="dsh-draft">
        {JSON.stringify(controller.dshDraft)}
      </output>
      <output data-testid="dsh-errors">
        {JSON.stringify(controller.dshErrors)}
      </output>
      <button onClick={() => void controller.generatePreview()}>preview</button>
      <button
        onClick={() =>
          void controller.write({
            managedOverwrite: false,
            codexAuthChange: false,
            rebuild: [],
          })
        }
      >
        write
      </button>
      <button onClick={() => void controller.exportConfig()}>export</button>
    </>
  );
}

afterEach(() => {
  vi.useRealTimers();
});

describe("dsh panel controller", () => {
  it("starts from the applied route and reports no errors", async () => {
    const api = readyApi({
      discoverModels: vi
        .fn()
        .mockResolvedValue(discoveryFor("flow-dsh", { dsh: appliedRoute })),
    });
    render(<Harness api={api} />);
    await waitFor(() =>
      expect(screen.getByTestId("phase")).toHaveTextContent("editing"),
    );

    const draft = JSON.parse(screen.getByTestId("dsh-draft").textContent ?? "");
    expect(draft.profiles).toEqual(["desktop"]);
    expect(draft.route_key).toBe("codeasier-router");
    expect(draft.api).toBe("openai-responses");
    expect(draft.models[0].context_window).toBe("1000");
    expect(
      JSON.parse(screen.getByTestId("dsh-errors").textContent ?? ""),
    ).toEqual([]);
    expect(screen.getByTestId("dirty")).toHaveTextContent("false");
    // v1 import/export carries nothing for dsh.
    expect(
      JSON.parse(screen.getByTestId("operations").textContent ?? ""),
    ).toMatchObject({ export: false, import: false });
  });

  it("refuses preview while the route is incomplete", async () => {
    const api = readyApi();
    render(<Harness api={api} />);
    await waitFor(() =>
      expect(screen.getByTestId("phase")).toHaveTextContent("editing"),
    );

    // A fresh route has no protocol and no models yet.
    const errors = JSON.parse(
      screen.getByTestId("dsh-errors").textContent ?? "",
    );
    expect(errors).toContain("api.required");
    expect(errors).toContain("models.required");

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    expect(api.previewAgents).not.toHaveBeenCalled();
  });

  it("sends the route on preview and write, and marks the panel dirty", async () => {
    const api = readyApi({
      discoverModels: vi
        .fn()
        .mockResolvedValue(discoveryFor("flow-dsh", { dsh: appliedRoute })),
    });
    render(<Harness api={api} />);
    await waitFor(() =>
      expect(screen.getByTestId("phase")).toHaveTextContent("editing"),
    );

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    await waitFor(() =>
      expect(screen.getByTestId("phase")).toHaveTextContent("previewing"),
    );
    expect(api.previewAgents).toHaveBeenCalledWith(
      ["dsh"],
      "flow-dsh",
      "catalog-flow-dsh",
      { version: 1 },
      {},
      appliedRoute,
    );

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "write" }));
    });
    await waitFor(() => expect(api.writeAgents).toHaveBeenCalledTimes(1));
    expect(api.writeAgents).toHaveBeenCalledWith(
      ["dsh"],
      "flow-dsh",
      "catalog-flow-dsh",
      { version: 1 },
      "revision",
      false,
      false,
      [],
      appliedRoute,
    );
  });

  it("drops its own header controls and phase rail when embedded in the wizard", async () => {
    const api = readyApi({
      discoverModels: vi
        .fn()
        .mockResolvedValue(discoveryFor("flow-dsh", { dsh: appliedRoute })),
    });
    const { container } = renderWithI18n(
      <AgentPanel
        api={api}
        target="dsh"
        embedded
        onBack={() => undefined}
        onNavigateToApiKeys={() => undefined}
      />,
    );
    expect(await screen.findByLabelText("route key")).toHaveValue(
      "codeasier-router",
    );
    // The page wizard owns the stepper; the panel keeps its own way back to
    // Agent selection so no control is lost by embedding.
    expect(container.querySelector(".agent-phase-rail")).toBeNull();
    expect(
      screen.getByRole("button", { name: "返回 Agent 概览" }),
    ).toBeVisible();
    // The region is still named by the Agent heading.
    expect(screen.getByRole("heading", { name: "dsh" })).toBeVisible();
  });

  it("renders the dsh form with the selectable profiles", async () => {
    const api = readyApi({
      discoverModels: vi
        .fn()
        .mockResolvedValue(discoveryFor("flow-dsh", { dsh: appliedRoute })),
    });
    renderWithI18n(
      <AgentPanel
        api={api}
        target="dsh"
        onBack={() => undefined}
        onNavigateToApiKeys={() => undefined}
      />,
    );
    const routeKey = await screen.findByLabelText("route key");
    expect(routeKey).toHaveValue("codeasier-router");
    expect(screen.getByLabelText("凭据引用名")).toHaveValue(
      "CODEASIER_ROUTER_API_KEY",
    );
    expect(screen.getByRole("checkbox", { name: /desktop/ })).toBeChecked();
    expect(
      screen.getByRole("checkbox", { name: /headless/ }),
    ).not.toBeChecked();
    // The scope and overlay limits are always stated next to the form.
    expect(screen.getByText(/只会改写被选中的 profile/)).toBeVisible();
    expect(screen.getByText(/无法静态检查 dsh 启动器 overlay/)).toBeVisible();
  });
});
