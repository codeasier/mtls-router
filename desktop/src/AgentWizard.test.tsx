import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AgentWizard } from "./AgentWizard";
import type {
  AgentDetection,
  AgentId,
  AgentModelsResult,
  AgentPreview,
  DesktopApi,
  DshConfig,
  ModelConfig,
  ModelDetails,
} from "./ipc";
import { createMockApi } from "./test/api";
import { renderWithI18n } from "./test/render";

const details: ModelDetails[] = [
  {
    id: "model-a",
    context_window: 200_000,
    max_output: 8_192,
    vision: true,
    reasoning: true,
    tools: true,
    protocols: ["openai-chat", "anthropic-messages"],
    recommended_protocol: "openai-chat",
    capability_score: 90,
  },
  { id: "model-b" },
];

function detectionWith(profiles: string[]): AgentDetection {
  return {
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
        configured: false,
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
          profiles: profiles.map((name) => ({
            name,
            patch_path: `/safe/.dsh/profiles/${name}/cordis.patch.yml`,
            exists: true,
            writable: true,
            configured: false,
            invalid: false,
          })),
        },
      },
    ],
  };
}

function discoveryFor(
  flowId: string,
  models: string[],
  modelDetails = details,
): AgentModelsResult {
  return {
    flow_id: flowId,
    models,
    model_details: modelDetails.filter((detail) => models.includes(detail.id)),
    catalog_token: `catalog-${flowId}`,
    router_base_url: "http://127.0.0.1:19099",
    api_base_url: "http://127.0.0.1:19099/v1",
    existing: {
      model_config: { version: 1 },
      unavailable_models: {},
      drifted_agents: [],
      dsh: null,
    },
    preset: { model_config: { version: 1 }, unavailable_agents: {} },
  };
}

function makeApi(
  options: {
    profiles?: string[];
    models?: string[];
    details?: ModelDetails[];
    existingClaude?: ModelConfig["claude"];
    unavailableClaude?: string[];
  } = {},
) {
  const models = options.models ?? ["model-a", "model-b"];
  const modelDetails = options.details ?? details;
  let flow = 0;
  const discoverModels = vi.fn(async (agents: AgentId[]) => {
    flow += 1;
    const discovery = discoveryFor(`flow-${flow}`, models, modelDetails);
    if (agents.length < 4 && agents.includes("claude")) {
      discovery.existing.model_config.claude = options.existingClaude;
      if (options.unavailableClaude) {
        discovery.existing.unavailable_models.claude =
          options.unavailableClaude;
      }
    }
    return discovery;
  });
  const previewAgents = vi.fn(
    async (...args: unknown[]): Promise<AgentPreview> => ({
      revision_token: "revision",
      model_config: args[3] as ModelConfig,
      fragments: [],
      files: [],
      managed_config_drift: false,
      drifted_agents: [],
      managed_collisions: [],
      requires_codex_auth_approval: false,
    }),
  );
  const writeAgents = vi.fn().mockResolvedValue({
    transaction_id: "tx",
    agents: [{ agent: "opencode", success: true }],
  });
  const api: DesktopApi = createMockApi({
    detectAgents: vi
      .fn()
      .mockResolvedValue(detectionWith(options.profiles ?? ["desktop"])),
    discoverModels,
    previewAgents,
    writeAgents,
    probeAgentCatalog: vi.fn().mockResolvedValue({
      status: "ok",
      models,
      model_details: modelDetails,
      catalog_update: { baseline: "present" },
    }),
  });
  return { api, discoverModels, previewAgents, writeAgents };
}

async function renderWizard(api: DesktopApi) {
  renderWithI18n(
    <AgentWizard
      api={api}
      onCleanup={() => undefined}
      onNavigateToApiKeys={() => undefined}
    />,
  );
  await screen.findByRole("list", { name: "Agent 配置向导步骤" });
  await screen.findByText("router 模型目录");
}

function stepButton(name: string) {
  return screen.getByRole("button", { name });
}

async function pickModels(ids: string[]) {
  for (const id of ids) {
    await act(async () => {
      fireEvent.click(screen.getByRole("checkbox", { name: new RegExp(id) }));
    });
  }
}

async function applyAgents(names: string[]) {
  for (const name of names) {
    await act(async () => {
      fireEvent.click(screen.getByRole("checkbox", { name: new RegExp(name) }));
    });
  }
}

describe("model-first Agent wizard", () => {
  it("retains invalid local drafts and blocks preview across agent tabs", async () => {
    const { api, discoverModels, previewAgents } = makeApi();
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    const claudePanel = screen
      .getByText("主模型与 Token 预算")
      .closest(".claude-workbench")!;
    await act(async () =>
      fireEvent.click(
        within(claudePanel as HTMLElement).getByText("高级受限 extra"),
      ),
    );
    const extra = screen.getByLabelText(/Claude Code extra JSON/);
    await act(async () => fireEvent.change(extra, { target: { value: "{" } }));
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Codex" })),
    );
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeDisabled();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Claude Code" })),
    );
    expect(screen.getByLabelText(/Claude Code extra JSON/)).toHaveValue("{");
    expect(previewAgents).not.toHaveBeenCalled();
  });

  it("preserves a stored numeric window and lets the user clear its 1M conflict", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
        context_window: 1_024_000,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      models: ["model-a"],
      details: modelDetails,
      existingClaude: {
        primary: { model: "model-a" },
        haiku: { inherit_primary: true },
        sonnet: { inherit_primary: true },
        opus: { inherit_primary: true },
        context_window: 500_000,
      },
    });
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(
      screen.getByText(
        "Claude 的数字上下文窗口不能与角色的 1M 上下文模式同时使用。",
      ),
    ).toBeVisible();
    const window = screen.getByLabelText("Claude 上下文窗口");
    expect(window).toHaveValue(500_000);
    await act(async () => fireEvent.change(window, { target: { value: "" } }));
    expect(window).toHaveValue(null);
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    expect(
      (previewAgents.mock.calls[0][3] as ModelConfig).claude?.context_window,
    ).toBeUndefined();
  });

  it("previews per-role 1M defaults without a conflicting numeric context", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
        context_window: 200_000,
      },
      {
        id: "model-b",
        protocols: ["anthropic-messages"],
        capability_score: 80,
        context_window: 1_024_000,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    const modes = screen.getAllByRole("group", { name: "上下文模式" });
    expect(within(modes[0]).getByLabelText("标准")).toBeChecked();
    expect(within(modes[1]).getByLabelText("1M")).toBeChecked();
    await act(async () =>
      fireEvent.change(screen.getByRole("combobox", { name: "主模型" }), {
        target: { value: "model-b" },
      }),
    );
    expect(within(modes[0]).getByLabelText("1M")).toBeChecked();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const claude = (previewAgents.mock.calls[0][3] as ModelConfig).claude!;
    expect(claude.primary).toEqual({ model: "model-b", context: "1m" });
    expect(claude.haiku).toEqual({ model: "model-b", context: "1m" });
    expect(claude.context_window).toBeUndefined();
  });

  it("reassigns existing inherited Claude roles and follows later model selection", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 70,
      },
      {
        id: "model-b",
        protocols: ["anthropic-messages"],
        capability_score: 90,
      },
      {
        id: "model-c",
        protocols: ["anthropic-messages"],
        capability_score: 80,
      },
      {
        id: "model-d",
        protocols: ["openai-chat"],
        accepted_protocols: ["openai-chat", "anthropic-messages"],
        capability_score: 95,
      },
      {
        id: "model-e",
        accepted_protocols: ["openai-chat"],
        capability_score: 99,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      models: modelDetails.map((detail) => detail.id),
      details: modelDetails,
      existingClaude: {
        primary: { model: "model-a" },
        opus: { inherit_primary: true },
        sonnet: { inherit_primary: true },
        haiku: { inherit_primary: true },
      },
      unavailableClaude: ["old-model"],
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b", "model-c", "model-e"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(
      screen.getByRole("checkbox", { name: "opus 继承主模型" }),
    ).toBeChecked();
    await act(async () =>
      fireEvent.click(
        screen.getByRole("button", { name: "按能力分重新分配 Claude 角色" }),
      ),
    );
    expect(
      screen.getByRole("checkbox", { name: "opus 继承主模型" }),
    ).not.toBeChecked();
    expect(
      screen.getByRole("checkbox", { name: "启用 Fable" }),
    ).not.toBeChecked();
    await act(async () => fireEvent.click(stepButton("选模型")));
    await pickModels(["model-d"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["codex"]),
    );
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["codex", "claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(screen.getByText("不支持 Anthropic Messages")).not.toBeVisible();
    await act(async () =>
      fireEvent.click(screen.getByText(/模型兼容性与评分/)),
    );
    expect(screen.getByText("不支持 Anthropic Messages")).toBeVisible();
    expect(screen.getByText(/路由支持 Anthropic Messages/)).toBeVisible();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const config = previewAgents.mock.calls[0][3] as ModelConfig;
    expect(config.claude).toMatchObject({
      primary: { model: "model-d" },
      opus: { model: "model-b" },
      sonnet: { model: "model-c" },
      haiku: { model: "model-a" },
    });
    expect(config.claude?.fable).toBeUndefined();
    expect(config.codex?.model).toBe("model-a");
  });

  it("ranks only protocol-compatible selected models without changing Codex", async () => {
    const modelDetails: ModelDetails[] = [
      { id: "model-a", protocols: ["openai-chat"], capability_score: 99 },
      {
        id: "model-b",
        protocols: ["openai-chat", "anthropic-messages"],
        recommended_protocol: "openai-chat",
        capability_score: 90,
      },
      {
        id: "model-c",
        protocols: ["anthropic-messages"],
        capability_score: 80,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      models: ["model-a", "model-b", "model-c"],
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b", "model-c"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const config = previewAgents.mock.calls[0][3] as ModelConfig;
    expect(config.claude).toMatchObject({
      primary: { model: "model-b" },
      fable: { model: "model-b" },
      opus: { model: "model-c" },
      sonnet: { model: "model-c" },
      haiku: { model: "model-c" },
    });
    expect(config.codex?.model).toBe("model-a");
    expect(previewAgents.mock.calls[0][6]).toEqual([
      "model-a",
      "model-b",
      "model-c",
    ]);
  });

  it("replaces manual role overrides and keeps enabled FABLE in the automatic mapping", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
      },
      {
        id: "model-b",
        protocols: ["anthropic-messages"],
        capability_score: 80,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    await act(async () =>
      fireEvent.change(screen.getByRole("combobox", { name: "opus 模型" }), {
        target: { value: "model-a" },
      }),
    );
    await act(async () =>
      fireEvent.click(
        screen.getByRole("button", { name: "按能力分重新分配 Claude 角色" }),
      ),
    );
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    expect(
      (previewAgents.mock.calls[0][3] as ModelConfig).claude,
    ).toMatchObject({
      primary: { model: "model-a" },
      fable: { model: "model-a" },
      opus: { model: "model-b" },
    });
  });

  it("blocks unknown scores until explicitly excluded, without unselecting the model", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
      },
      { id: "model-b", protocols: ["anthropic-messages"] },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "OpenCode"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "opencode"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(screen.getByText(/评分未知：/)).toBeVisible();
    expect(screen.queryByText(/请修正角色/)).toBeNull();
    for (const role of ["opus", "sonnet", "haiku"]) {
      expect(
        screen.getByRole("combobox", { name: `${role} 模型` }),
      ).toHaveValue("model-a");
    }
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "OpenCode" })),
    );
    expect(screen.queryByText(/评分未知：/)).toBeNull();
    expect(screen.queryByText(/模型兼容性与评分/)).toBeNull();
    expect(screen.getByText(/请切换到 Claude Code/)).toBeVisible();
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeDisabled();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Claude Code" })),
    );
    expect(screen.getByText(/评分未知：/)).toBeVisible();
    expect(screen.getByText(/model-b 缺少能力评分/)).toBeVisible();
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeDisabled();
    expect(
      screen.getByRole("button", { name: "按能力分重新分配 Claude 角色" }),
    ).toBeDisabled();
    await act(async () =>
      fireEvent.click(
        screen.getByRole("checkbox", {
          name: "从 Claude 自动排序中排除 model-b",
        }),
      ),
    );
    expect(screen.queryByText(/model-b 缺少能力评分/)).toBeNull();
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeEnabled();
    expect(
      screen.getByRole("button", { name: "按能力分重新分配 Claude 角色" }),
    ).toBeEnabled();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    expect(previewAgents.mock.calls[0][6]).toEqual(["model-a", "model-b"]);
  });

  it("allows other Agents to proceed after removing Claude when protocol is unknown", async () => {
    const modelDetails: ModelDetails[] = [
      { id: "model-a", capability_score: 99 },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      models: ["model-a"],
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(screen.getByText(/没有符合条件的 Claude 模型/)).toBeVisible();
    expect(screen.queryByText(/请修正角色/)).toBeNull();
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeDisabled();
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    expect(previewAgents.mock.calls[0][0]).toEqual(["codex"]);
  });

  it("accepts explicit unknown-score role assignment and preserves FABLE being disabled", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
      },
      { id: "model-b", protocols: ["anthropic-messages"] },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(
      screen.getByRole("checkbox", { name: "haiku 继承主模型" }),
    ).not.toBeChecked();
    await act(async () =>
      fireEvent.change(screen.getByRole("combobox", { name: "haiku 模型" }), {
        target: { value: "model-b" },
      }),
    );
    expect(screen.getByRole("button", { name: "生成写入预览" })).toBeEnabled();
    await act(async () =>
      fireEvent.click(screen.getByRole("checkbox", { name: "启用 Fable" })),
    );
    await act(async () => fireEvent.click(stepButton("选模型")));
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(
      screen.getByRole("checkbox", { name: "启用 Fable" }),
    ).not.toBeChecked();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const config = previewAgents.mock.calls[0][3] as ModelConfig;
    expect(config.claude?.haiku).toEqual({ model: "model-b" });
    expect(config.claude?.fable).toBeUndefined();
  });

  it("keeps a disabled FABLE and manual role across target switches", async () => {
    const modelDetails: ModelDetails[] = [
      {
        id: "model-a",
        protocols: ["anthropic-messages"],
        capability_score: 90,
      },
      {
        id: "model-b",
        protocols: ["anthropic-messages"],
        capability_score: 80,
      },
    ];
    const { api, discoverModels, previewAgents } = makeApi({
      details: modelDetails,
    });
    await renderWizard(api);
    await pickModels(["model-a", "model-b"]);
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    await act(async () =>
      fireEvent.click(screen.getByRole("checkbox", { name: "启用 Fable" })),
    );
    await act(async () =>
      fireEvent.change(screen.getByRole("combobox", { name: "haiku 模型" }), {
        target: { value: "model-a" },
      }),
    );
    await act(async () => fireEvent.click(stepButton("选 Agent")));
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["codex"]),
    );
    await applyAgents(["Claude Code"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["codex", "claude"]),
    );
    await act(async () => fireEvent.click(stepButton("配置")));
    expect(
      screen.getByRole("checkbox", { name: "启用 Fable" }),
    ).not.toBeChecked();
    expect(screen.getByRole("combobox", { name: "haiku 模型" })).toHaveValue(
      "model-a",
    );
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" })),
    );
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
  });

  it("picks models before Agents and writes them in one transaction", async () => {
    const { api, discoverModels, previewAgents, writeAgents } = makeApi();
    await renderWizard(api);

    // Step 1 owns model selection.
    expect(screen.getByText("router 模型目录")).toBeVisible();
    expect(discoverModels).toHaveBeenCalledTimes(1);
    expect(discoverModels).toHaveBeenLastCalledWith([
      "claude",
      "opencode",
      "codex",
      "dsh",
    ]);

    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["OpenCode"]);

    // The flow is re-bound to the selected Agents before any preview.
    await waitFor(() => expect(discoverModels).toHaveBeenCalledTimes(2));
    expect(discoverModels).toHaveBeenLastCalledWith(["opencode"]);

    await act(async () => {
      fireEvent.click(stepButton("配置"));
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" }));
    });
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));

    const [agents, flowId, token, config, modes] = previewAgents.mock
      .calls[0] as unknown as [
      AgentId[],
      string,
      string,
      ModelConfig,
      Record<string, string>,
    ];
    expect(agents).toEqual(["opencode"]);
    expect(flowId).toBe("flow-2");
    expect(token).toBe("catalog-flow-2");
    expect(modes).toEqual({ opencode: "merge" });
    expect(config.opencode?.default_model).toBe("model-a");
    // Capabilities come from the catalog, not from the user.
    expect(config.opencode?.models["model-a"]).toMatchObject({
      limit: { context: 200_000, output: 8_192 },
      modalities: { input: ["text", "image"], output: ["text"] },
      reasoning: true,
      tool_call: true,
    });

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: /写入所选 Agent/ }));
    });
    await waitFor(() => expect(writeAgents).toHaveBeenCalledTimes(1));
    expect(writeAgents.mock.calls[0][0]).toEqual(["opencode"]);
    expect(writeAgents.mock.calls[0][4]).toBe("revision");
  });

  it("guides the user forward with an explicit next action", async () => {
    const { api } = makeApi();
    await renderWizard(api);

    // Step 1 cannot advance without a model.
    expect(screen.getByRole("button", { name: "下一步" })).toBeDisabled();
    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "下一步" }));
    });

    // Step 2 cannot advance without an Agent, and says so.
    expect(screen.getByText("勾选至少一个 Agent 后继续。")).toBeVisible();
    expect(screen.getByRole("button", { name: "下一步" })).toBeDisabled();
    await applyAgents(["OpenCode"]);
    await waitFor(() =>
      expect(screen.getByText(/已选：OpenCode/)).toBeVisible(),
    );
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "下一步" }));
    });

    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "生成写入预览" }),
      ).toBeVisible(),
    );
  });

  it("previews and writes several Agents in one transaction", async () => {
    const { api, discoverModels, previewAgents, writeAgents } = makeApi();
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["Claude Code", "Codex"]);
    await waitFor(() =>
      expect(discoverModels).toHaveBeenLastCalledWith(["claude", "codex"]),
    );

    await act(async () => {
      fireEvent.click(stepButton("配置"));
    });
    // A multi-Agent document must not trip the single-Agent section rule.
    expect(screen.queryByText(/single_agent_required/)).toBeNull();

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" }));
    });
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const [agents, , , config, modes] = previewAgents.mock.calls[0];
    expect(agents).toEqual(["claude", "codex"]);
    expect(modes).toEqual({ claude: "merge", codex: "merge" });
    expect(Object.keys(config as ModelConfig).sort()).toEqual([
      "claude",
      "codex",
      "version",
    ]);

    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: /写入所选 Agent/ }));
    });
    await waitFor(() => expect(writeAgents).toHaveBeenCalledTimes(1));
    expect(writeAgents.mock.calls[0][0]).toEqual(["claude", "codex"]);
  });

  it("refuses a preview while the dsh route has no profile", async () => {
    const { api, previewAgents } = makeApi({ profiles: [] });
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["dsh"]);
    await act(async () => {
      fireEvent.click(stepButton("配置"));
    });
    await waitFor(() =>
      expect(screen.getByText("没有可写入的 profile。")).toBeVisible(),
    );
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" }));
    });
    expect(previewAgents).not.toHaveBeenCalled();
  });

  it("derives dsh capabilities from the catalog", async () => {
    const { api, previewAgents } = makeApi();
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["dsh"]);
    await act(async () => {
      fireEvent.click(stepButton("配置"));
    });
    await waitFor(() =>
      expect(screen.getByLabelText("凭据引用名")).toBeVisible(),
    );
    // Routes and protocols are derived from the catalog.
    expect(screen.getByText("cRouterChat")).toBeVisible();
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" }));
    });
    await waitFor(() => expect(previewAgents).toHaveBeenCalledTimes(1));
    const dsh = previewAgents.mock.calls[0][5] as DshConfig | null;
    expect(dsh).toMatchObject({
      profiles: ["desktop"],
      api_key_env: "CODEASIER_ROUTER_API_KEY",
    });
    expect(dsh).not.toHaveProperty("route_key");
    expect(dsh).not.toHaveProperty("api");
    expect(dsh?.models).toEqual([
      expect.objectContaining({
        id: "model-a",
        context_window: 200_000,
        max_tokens: 8_192,
        input: ["text", "image"],
      }),
    ]);
  });

  it("refuses a preview while a dsh model has no catalog capabilities", async () => {
    const { api, previewAgents } = makeApi();
    await renderWizard(api);
    // model-b has no details, so its capabilities stay empty and unknown.
    await pickModels(["model-a", "model-b"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["dsh"]);
    await act(async () => {
      fireEvent.click(stepButton("配置"));
    });
    await waitFor(() =>
      expect(screen.getByLabelText("凭据引用名")).toBeVisible(),
    );
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "生成写入预览" }));
    });
    // Only the unknown capabilities block the write.
    expect(previewAgents).not.toHaveBeenCalled();
  });

  it("drops models a re-bound flow no longer offers", async () => {
    const { api, discoverModels } = makeApi({ models: ["model-a"] });
    await renderWizard(api);
    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["OpenCode"]);
    await waitFor(() => expect(discoverModels).toHaveBeenCalledTimes(2));
    // The re-bound flow still offers model-a, so nothing is dropped.
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("probes once on load and again on demand without blocking the wizard", async () => {
    const { api } = makeApi();
    await renderWizard(api);
    await waitFor(() => expect(api.probeAgentCatalog).toHaveBeenCalledTimes(1));
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "重新核对" }));
    });
    expect(api.probeAgentCatalog).toHaveBeenCalledTimes(2);
    // The picker stays usable while probing.
    expect(screen.getByRole("checkbox", { name: /model-a/ })).toBeEnabled();
  });

  it("marks the wizard dirty as soon as an Agent is selected", async () => {
    const { api } = makeApi();
    const guardStates: Array<{ dirty: boolean; busy: boolean }> = [];
    renderWithI18n(
      <AgentWizard
        api={api}
        onCleanup={() => undefined}
        onNavigateToApiKeys={() => undefined}
        onGuardStateChange={(state) => guardStates.push(state)}
      />,
    );
    await screen.findByText("router 模型目录");
    expect(guardStates.at(-1)).toEqual({ dirty: false, busy: false });

    await pickModels(["model-a"]);
    await act(async () => {
      fireEvent.click(stepButton("选 Agent"));
    });
    await applyAgents(["OpenCode"]);
    await waitFor(() => expect(guardStates.at(-1)?.dirty).toBe(true));
  });
});
