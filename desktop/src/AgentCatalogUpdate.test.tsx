import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type {
  AgentCatalogProbeResult,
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

function discoveryFor(flowId: string): AgentModelsResult {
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
      dsh: appliedRoute,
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

function driftedProbe(): AgentCatalogProbeResult {
  return {
    status: "ok",
    models: ["model-a"],
    model_details: [
      { id: "model-a", context_window: 2000, max_output: 200, vision: true },
    ],
    catalog_update: {
      baseline: "present",
      drifted: [{ id: "model-a", fields: ["context_window", "max_output"] }],
      missing: ["model-gone"],
      added: ["model-new"],
    },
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
    probeAgentCatalog: vi.fn().mockResolvedValue(driftedProbe()),
    ...overrides,
  });
}

function Harness({ api }: { api: DesktopApi }) {
  const controller = useAgentPanelController({
    api,
    target: "dsh",
    onDirtyChange: () => undefined,
  });
  return (
    <>
      <output data-testid="phase">{controller.phase.kind}</output>
      <output data-testid="dirty">{String(controller.dirty)}</output>
      <output data-testid="probe">
        {JSON.stringify(controller.catalogProbe)}
      </output>
      <output data-testid="dsh-draft">
        {JSON.stringify(controller.dshDraft)}
      </output>
      <button onClick={() => void controller.probeCatalog()}>probe</button>
      <button onClick={() => controller.returnToEditing()}>edit</button>
      <button onClick={() => controller.adoptCatalogValues("model-a")}>
        adopt
      </button>
      <button
        onClick={() => {
          if (!controller.dshDraft) return;
          controller.setDshDraft({
            ...controller.dshDraft,
            models: controller.dshDraft.models.map((model) => ({
              ...model,
              context_window: "4242",
              overridden: { ...model.overridden, context_window: true },
            })),
          });
        }}
      >
        override
      </button>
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
    </>
  );
}

async function renderReady(api: DesktopApi) {
  render(<Harness api={api} />);
  await waitFor(() =>
    expect(screen.getByTestId("phase")).toHaveTextContent("editing"),
  );
}

function draft() {
  return JSON.parse(screen.getByTestId("dsh-draft").textContent ?? "");
}

describe("catalog probe", () => {
  it("probes once when the catalog flow is ready and again on demand", async () => {
    const api = readyApi();
    await renderReady(api);
    await waitFor(() => expect(api.probeAgentCatalog).toHaveBeenCalledTimes(1));
    expect(screen.getByTestId("probe")).toHaveTextContent('"status":"ok"');

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "probe" }));
    });
    expect(api.probeAgentCatalog).toHaveBeenCalledTimes(2);
  });

  it("never blocks configuration when the catalog cannot be confirmed", async () => {
    const api = readyApi({
      probeAgentCatalog: vi.fn().mockRejectedValue(new Error("offline")),
    });
    await renderReady(api);
    await waitFor(() =>
      expect(screen.getByTestId("probe")).toHaveTextContent(
        '"status":"unconfirmed"',
      ),
    );
    expect(draft().models[0].context_window).toBe("1000");
    expect(screen.getByTestId("dirty")).toHaveTextContent("false");

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    await waitFor(() => expect(api.previewAgents).toHaveBeenCalledTimes(1));
  });

  it("reports an unusable baseline instead of inventing changes", async () => {
    const api = readyApi({
      probeAgentCatalog: vi.fn().mockResolvedValue({
        status: "ok",
        models: ["model-a"],
        model_details: [{ id: "model-a", context_window: 2000 }],
        catalog_update: { baseline: "undeterminable" },
      }),
    });
    await renderReady(api);
    await waitFor(() =>
      expect(screen.getByTestId("probe")).toHaveTextContent(
        '"baseline":"undeterminable"',
      ),
    );
    expect(draft().models[0].context_window).toBe("1000");
    expect(screen.getByTestId("dirty")).toHaveTextContent("false");
  });

  it("adopting router values edits the draft and requires a new preview", async () => {
    const api = readyApi();
    await renderReady(api);
    await waitFor(() =>
      expect(screen.getByTestId("probe")).toHaveTextContent('"status":"ok"'),
    );

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    await waitFor(() => expect(api.previewAgents).toHaveBeenCalledTimes(1));

    // Adoption is a draft edit: it is only offered while editing.
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "edit" }));
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "adopt" }));
    });
    const adopted = draft().models[0];
    expect(adopted.context_window).toBe("2000");
    expect(adopted.max_tokens).toBe("200");
    expect(adopted.input).toEqual(["text", "image"]);
    expect(adopted.overridden.context_window).toBe(false);
    expect(screen.getByTestId("dirty")).toHaveTextContent("true");

    // The adopted value is a draft edit: it must not reach the router before a
    // fresh preview.
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "write" }));
    });
    expect(api.writeAgents).not.toHaveBeenCalled();

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    await waitFor(() => expect(api.previewAgents).toHaveBeenCalledTimes(2));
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
      expect.objectContaining({
        models: [
          expect.objectContaining({
            id: "model-a",
            context_window: 2000,
            max_tokens: 200,
            input: ["text", "image"],
          }),
        ],
      }),
    );
  });

  it("refuses adoption outside the editing phase", async () => {
    const api = readyApi();
    await renderReady(api);
    await waitFor(() =>
      expect(screen.getByTestId("probe")).toHaveTextContent('"status":"ok"'),
    );
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "preview" }));
    });
    await waitFor(() =>
      expect(screen.getByTestId("phase")).toHaveTextContent("previewing"),
    );

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "adopt" }));
    });
    expect(draft().models[0].context_window).toBe("1000");
    expect(screen.getByTestId("dirty")).toHaveTextContent("false");
  });

  it("a probe never reverts a user override", async () => {
    const api = readyApi();
    await renderReady(api);
    await waitFor(() =>
      expect(screen.getByTestId("probe")).toHaveTextContent('"status":"ok"'),
    );

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "override" }));
    });
    expect(draft().models[0].context_window).toBe("4242");

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "probe" }));
    });
    expect(api.probeAgentCatalog).toHaveBeenCalledTimes(2);
    expect(draft().models[0].context_window).toBe("4242");
    expect(draft().models[0].overridden.context_window).toBe(true);
  });

  it("shows the three change categories and offers adoption only for the route", async () => {
    const api = readyApi({
      probeAgentCatalog: vi.fn().mockResolvedValue({
        ...driftedProbe(),
        catalog_update: {
          baseline: "present",
          drifted: [
            { id: "model-a", fields: ["context_window"] },
            { id: "model-other", fields: ["max_output"] },
          ],
          missing: ["model-gone"],
          added: ["model-new"],
        },
      }),
    });
    renderWithI18n(
      <AgentPanel
        api={api}
        target="dsh"
        onBack={() => undefined}
        onNavigateToApiKeys={() => undefined}
      />,
    );
    expect(await screen.findByText("能力变化")).toBeVisible();
    expect(screen.getByText("已配置但 router 已移除")).toBeVisible();
    expect(screen.getByText("router 新增模型")).toBeVisible();
    expect(screen.getByText("model-gone")).toBeVisible();
    expect(screen.getByText("model-new")).toBeVisible();
    // Only a model the route writes can adopt router values.
    expect(
      screen.getAllByRole("button", { name: "采用 router 新值" }),
    ).toHaveLength(1);
    expect(screen.getByText("未用于当前 route")).toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: "重新核对" }));
    await waitFor(() => expect(api.probeAgentCatalog).toHaveBeenCalledTimes(2));
  });
});
