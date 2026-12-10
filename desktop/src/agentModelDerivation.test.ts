import { describe, expect, it } from "vitest";

import {
  buildDshModelDrafts,
  buildModelConfig,
  capabilityProvenance,
  capabilitySummary,
  deriveOpenCodeModel,
  droppedDshModels,
  type ModelSelectionState,
} from "./agentModelDerivation";
import type { DshAppliedConfig, ModelConfig, ModelDetails } from "./ipc";

const details: ModelDetails[] = [
  {
    id: "model-a",
    context_window: 200_000,
    max_output: 8_192,
    vision: true,
    pdf: true,
    reasoning: true,
    tools: true,
  },
  {
    id: "model-b",
    context_length: 128_000,
    max_completion_tokens: 4_096,
  },
  { id: "model-c" },
];

const selection: ModelSelectionState = {
  models: ["model-a", "model-b", "model-c"],
  primary: "model-a",
};

describe("model derivation", () => {
  it("derives OpenCode capabilities and leaves unknown details empty", () => {
    expect(deriveOpenCodeModel(details[0])).toEqual({
      limit: { context: 200_000, output: 8_192 },
      modalities: { input: ["text", "image", "pdf"], output: ["text"] },
      reasoning: true,
      tool_call: true,
    });
    // Fallback field names are honoured.
    expect(deriveOpenCodeModel(details[1]).limit).toEqual({
      context: 128_000,
      output: 4_096,
    });
    // Nothing is invented for a model without details.
    expect(deriveOpenCodeModel(details[2])).toEqual({});
    expect(deriveOpenCodeModel(undefined)).toEqual({});
  });

  it("never writes a half-known limit", () => {
    expect(
      deriveOpenCodeModel({ id: "m", context_window: 1_000 }).limit,
    ).toBeUndefined();
    expect(
      deriveOpenCodeModel({ id: "m", max_output: 512 }).limit,
    ).toBeUndefined();
  });

  it("builds only the selected shared sections and none for dsh", () => {
    const config = buildModelConfig({
      targets: ["claude", "opencode", "dsh"],
      selection,
      details,
      existing: {},
    });
    expect(Object.keys(config).sort()).toEqual([
      "claude",
      "opencode",
      "version",
    ]);
    expect(config.claude?.primary).toEqual({ model: "model-a" });
    expect(config.claude?.context_window).toBe(200_000);
    expect(config.claude?.max_output_tokens).toBe(8_192);
    expect(config.claude?.haiku).toEqual({ inherit_primary: true });
    expect(config.opencode?.default_model).toBe("model-a");
    expect(Object.keys(config.opencode?.models ?? {})).toEqual([
      "model-a",
      "model-b",
      "model-c",
    ]);
    expect(config.opencode?.models["model-a"]).toMatchObject({
      limit: { context: 200_000, output: 8_192 },
      reasoning: true,
    });
    // No details means no capability fields at all.
    expect(config.opencode?.models["model-c"]).toEqual({});
  });

  it("writes an empty document when only dsh is selected", () => {
    expect(
      buildModelConfig({
        targets: ["dsh"],
        selection,
        details,
        existing: {},
      }),
    ).toEqual({ version: 1 });
  });

  it("keeps a defined field over the catalog and fills the rest", () => {
    const existing: Partial<ModelConfig> = {
      opencode: {
        default_model: "model-b",
        models: {
          "model-a": {
            name: "Manual name",
            limit: { context: 1, output: 2 },
            reasoning: false,
          },
        },
      },
    };
    const config = buildModelConfig({
      targets: ["opencode"],
      selection,
      details,
      existing,
    });
    const model = config.opencode?.models["model-a"];
    expect(model?.name).toBe("Manual name");
    expect(model?.limit).toEqual({ context: 1, output: 2 });
    expect(model?.reasoning).toBe(false);
    // Fields the user left open still follow the catalog.
    expect(model?.tool_call).toBe(true);
    expect(model?.modalities).toEqual({
      input: ["text", "image", "pdf"],
      output: ["text"],
    });
  });

  it("follows a new primary for derived values and keeps manual ones", () => {
    const previous = buildModelConfig({
      targets: ["claude", "codex"],
      selection,
      details,
      existing: {},
    });
    // The user overrides Codex' context window by hand.
    const edited: ModelConfig = {
      ...previous,
      codex: { ...previous.codex!, context_window: 4_242 },
    };
    const next = buildModelConfig({
      targets: ["claude", "codex"],
      selection: { models: ["model-a", "model-b"], primary: "model-b" },
      details,
      existing: {},
      previous: { config: edited, primary: "model-a" },
    });
    expect(next.claude?.primary).toEqual({ model: "model-b" });
    // Derived from the old primary, so it follows the new one.
    expect(next.claude?.context_window).toBe(128_000);
    // The manual value is never reverted.
    expect(next.codex?.context_window).toBe(4_242);
    expect(next.codex?.model).toBe("model-b");
  });

  it("keeps a role model only while it stays in the selection", () => {
    const existing: Partial<ModelConfig> = {
      claude: {
        primary: { model: "model-a" },
        haiku: { model: "model-c" },
        sonnet: { inherit_primary: true },
        opus: { inherit_primary: true },
      },
    };
    const kept = buildModelConfig({
      targets: ["claude"],
      selection,
      details,
      existing,
    });
    expect(kept.claude?.haiku).toEqual({ model: "model-c" });

    const dropped = buildModelConfig({
      targets: ["claude"],
      selection: { models: ["model-a"], primary: "model-a" },
      details,
      existing,
    });
    expect(dropped.claude?.haiku).toEqual({ inherit_primary: true });
  });

  it("derives dsh drafts and reports models the selection drops", () => {
    const applied: DshAppliedConfig = {
      profiles: ["desktop"],
      api_key_env: "CODEASIER_ROUTER_API_KEY",
      routes: [
        {
          route_key: "cRouterResp",
          api: "openai-responses",
          models: [
            {
              id: "model-a",
              context_window: 1,
              max_tokens: 2,
              input: ["text"],
            },
            {
              id: "model-old",
              context_window: 3,
              max_tokens: 4,
              input: ["text"],
            },
          ],
        },
      ],
    };
    const drafts = buildDshModelDrafts(selection, details, applied);
    expect(drafts.map((draft) => draft.id)).toEqual([
      "model-a",
      "model-b",
      "model-c",
    ]);
    // An existing route model keeps its values as overrides.
    expect(drafts[0].context_window).toBe("1");
    expect(drafts[0].overridden.context_window).toBe(true);
    // A newly selected model follows the catalog.
    expect(drafts[1].context_window).toBe("128000");
    expect(drafts[1].max_tokens).toBe("4096");
    expect(drafts[1].overridden.context_window).toBe(false);
    // No details means the fields stay empty and must be filled by hand.
    expect(drafts[2].context_window).toBe("");
    expect(drafts[2].input).toEqual(["text"]);

    expect(
      droppedDshModels(selection, applied).map((model) => model.id),
    ).toEqual(["model-old"]);
  });

  it("classifies where a capability value came from", () => {
    expect(capabilityProvenance(200_000, 200_000)).toBe("derived");
    expect(capabilityProvenance(1, 200_000)).toBe("manual");
    expect(capabilityProvenance(undefined, 200_000)).toBe("unknown");
    expect(capabilityProvenance(undefined, undefined)).toBe("unknown");
    expect(capabilityProvenance(7, undefined)).toBe("manual");
  });

  it("summarises capabilities for the picker without inventing values", () => {
    expect(capabilitySummary(details[0])).toEqual({
      context: 200_000,
      output: 8_192,
      input: ["text", "image", "pdf"],
      reasoning: true,
      tools: true,
    });
    expect(capabilitySummary(details[2])).toEqual({
      context: null,
      output: null,
      input: null,
      reasoning: null,
      tools: null,
    });
  });
});
