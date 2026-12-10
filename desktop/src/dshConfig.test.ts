import { describe, expect, it } from "vitest";

import {
  buildDshConfig,
  deriveDshRoutes,
  buildDshModel,
  defaultDshDraft,
  deriveDshModel,
  dshModelDraftFromConfig,
  emptyDshModelDraft,
  isDshDirty,
  normalizeDshConfig,
  refreshDshModelDraft,
  selectableDshProfiles,
  validateDshConfig,
} from "./dshConfig";
import type {
  DshAppliedConfig,
  DshConfig,
  DshInputModality,
  DshState,
  ModelDetails,
} from "./ipc";

function state(overrides: Partial<DshState> = {}): DshState {
  return {
    home: "/home/.dsh",
    credentials_path: "/home/.dsh/.credentials.yaml",
    home_patch_path: "/home/.dsh/cordis.patch.yml",
    home_patch_overrides: false,
    profiles: [
      {
        name: "desktop",
        patch_path: "/home/.dsh/profiles/desktop/cordis.patch.yml",
        exists: true,
        writable: true,
        configured: false,
        invalid: false,
      },
      {
        name: "headless",
        patch_path: "/home/.dsh/profiles/headless/cordis.patch.yml",
        exists: true,
        writable: true,
        configured: false,
        invalid: false,
      },
    ],
    ...overrides,
  };
}

function config(overrides: Partial<DshConfig> = {}): DshConfig {
  return {
    profiles: ["desktop"],
    api_key_env: "CODEASIER_ROUTER_API_KEY",
    models: [
      {
        id: "model-a",
        context_window: 200000,
        max_tokens: 8192,
        input: ["text"],
      },
    ],
    ...overrides,
  };
}

describe("deriveDshModel", () => {
  it("maps catalog capability onto the fields dsh requires", () => {
    const details: ModelDetails = {
      id: "model-a",
      context_window: 128000,
      max_output: 4096,
      vision: true,
    };
    expect(deriveDshModel(details)).toEqual({
      context_window: 128000,
      max_tokens: 4096,
      input: ["text", "image"],
    });
  });

  it("falls back to the alternate catalog spellings", () => {
    expect(
      deriveDshModel({
        id: "model-a",
        context_length: 32000,
        max_completion_tokens: 2048,
      }),
    ).toEqual({
      context_window: 32000,
      max_tokens: 2048,
      input: ["text"],
    });
  });

  it("reports unknown capabilities instead of defaulting them", () => {
    expect(deriveDshModel(undefined)).toEqual({
      context_window: null,
      max_tokens: null,
      input: ["text"],
    });
    expect(deriveDshModel({ id: "model-a", context_window: 0 })).toEqual({
      context_window: null,
      max_tokens: null,
      input: ["text"],
    });
  });
});

describe("refreshDshModelDraft", () => {
  it("fills derived fields and keeps user overrides", () => {
    const draft = emptyDshModelDraft("model-a");
    const derived = refreshDshModelDraft(draft, {
      id: "model-a",
      context_window: 1000,
      max_output: 100,
      vision: true,
    });
    expect(derived.context_window).toBe("1000");
    expect(derived.max_tokens).toBe("100");
    expect(derived.input).toEqual(["text", "image"]);

    const overridden = {
      ...derived,
      context_window: "999",
      overridden: { ...derived.overridden, context_window: true },
    };
    const refreshed = refreshDshModelDraft(overridden, {
      id: "model-a",
      context_window: 5000,
      max_output: 500,
    });
    expect(refreshed.context_window).toBe("999");
    expect(refreshed.max_tokens).toBe("500");
  });

  it("does not blank an overridden field when details disappear", () => {
    const draft = {
      ...emptyDshModelDraft("model-a"),
      max_tokens: "77",
      overridden: {
        context_window: false,
        max_tokens: true,
        input: true,
        name: false,
      },
    };
    const refreshed = refreshDshModelDraft(draft, undefined);
    expect(refreshed.max_tokens).toBe("77");
    expect(refreshed.input).toEqual(["text"]);
  });
});

describe("validateDshConfig", () => {
  it("accepts a well-formed managed route", () => {
    expect(validateDshConfig(config(), state())).toEqual([]);
  });

  it("requires at least one selected profile and caps the selection", () => {
    expect(validateDshConfig(config({ profiles: [] }), state())).toContain(
      "profiles.required",
    );
    const many = Array.from({ length: 12 }, (_, index) => `p${index}`);
    expect(validateDshConfig(config({ profiles: many }), state())).toContain(
      "profiles.tooMany",
    );
  });

  it("rejects unknown, duplicated, and unusable profiles", () => {
    expect(
      validateDshConfig(config({ profiles: ["missing"] }), state()),
    ).toContain("profiles.unknown");
    expect(
      validateDshConfig(config({ profiles: ["desktop", "desktop"] }), state()),
    ).toContain("profiles.duplicate");
    expect(
      validateDshConfig(
        config({ profiles: ["broken"] }),
        state({
          profiles: [
            {
              name: "broken",
              patch_path: "/home/.dsh/profiles/broken/cordis.patch.yml",
              exists: true,
              writable: false,
              configured: false,
              invalid: true,
            },
          ],
        }),
      ),
    ).toContain("profiles.unwritable");
  });

  it("refuses to write when the home patch overrides the entry", () => {
    expect(
      validateDshConfig(config(), state({ home_patch_overrides: true })),
    ).toContain("homePatch.override");
  });

  it("requires a POSIX credential reference", () => {
    expect(validateDshConfig(config({ api_key_env: "" }), state())).toContain(
      "ref.required",
    );
    expect(
      validateDshConfig(config({ api_key_env: "9lives" }), state()),
    ).toContain("ref.invalid");
    expect(
      validateDshConfig(config({ api_key_env: "has-dash" }), state()),
    ).toContain("ref.invalid");
  });

  it("validates the model list", () => {
    expect(validateDshConfig(config({ models: [] }), state())).toContain(
      "models.required",
    );
    const model = config().models[0];
    expect(
      validateDshConfig(config({ models: [model, model] }), state()),
    ).toContain("models.duplicateId");
    expect(
      validateDshConfig(
        config({ models: [{ ...model, context_window: 0 }] }),
        state(),
      ),
    ).toContain("models.contextWindow");
    expect(
      validateDshConfig(
        config({ models: [{ ...model, max_tokens: 0 }] }),
        state(),
      ),
    ).toContain("models.maxTokens");
    expect(
      validateDshConfig(config({ models: [{ ...model, input: [] }] }), state()),
    ).toContain("models.input");
    expect(
      validateDshConfig(
        config({ models: [{ ...model, input: ["text", "text"] }] }),
        state(),
      ),
    ).toContain("models.input");
    expect(
      validateDshConfig(
        config({
          models: [
            { ...model, input: ["text", "video"] as DshInputModality[] },
          ],
        }),
        state(),
      ),
    ).toContain("models.input");
  });
});

describe("selectableDshProfiles", () => {
  it("hides unusable profiles and everything when the home patch overrides", () => {
    const withBroken = state({
      profiles: [
        ...state().profiles!,
        {
          name: "broken",
          patch_path: "/home/.dsh/profiles/broken/cordis.patch.yml",
          exists: true,
          writable: true,
          configured: false,
          invalid: true,
        },
      ],
    });
    expect(selectableDshProfiles(withBroken).map((p) => p.name)).toEqual([
      "desktop",
      "headless",
    ]);
    expect(
      selectableDshProfiles(state({ home_patch_overrides: true })),
    ).toEqual([]);
    expect(selectableDshProfiles(undefined)).toEqual([]);
  });
});

describe("drafts", () => {
  it("defaults to the desktop profile and derives routes from the catalog", () => {
    const draft = defaultDshDraft(state(), null, ["model-a"]);
    expect(draft.profiles).toEqual(["desktop"]);
    expect(draft.api_key_env).toBe("CODEASIER_ROUTER_API_KEY");
    expect(draft.models).toHaveLength(1);
    expect(draft.models[0].overridden).toEqual({
      context_window: false,
      max_tokens: false,
      input: false,
      name: false,
    });
  });

  it("falls back to the first usable profile and to none", () => {
    const noDesktop = state({
      profiles: state().profiles!.filter(
        (profile) => profile.name !== "desktop",
      ),
    });
    expect(defaultDshDraft(noDesktop, null, []).profiles).toEqual(["headless"]);
    expect(defaultDshDraft(undefined, null, []).profiles).toEqual([]);
  });

  it("adopts an applied configuration and keeps its profile and reference", () => {
    const applied: DshAppliedConfig = {
      profiles: ["desktop"],
      api_key_env: "CODEASIER_ROUTER_API_KEY",
      routes: [
        {
          route_key: "cRouterResp",
          api: "openai-responses",
          models: config().models,
        },
      ],
    };
    const draft = defaultDshDraft(state(), applied, ["model-a"]);
    expect(draft.profiles).toEqual(["desktop"]);
    expect(draft.api_key_env).toBe("CODEASIER_ROUTER_API_KEY");
    expect(draft.models[0].id).toBe("model-a");
  });

  it("derives one route per catalog protocol", () => {
    const models = [
      { id: "a" },
      { id: "b" },
      { id: "c" },
      { id: "d" },
    ];
    const details: ModelDetails[] = [
      { id: "a", recommended_protocol: "openai-chat" },
      { id: "b", recommended_protocol: "openai-resp" },
      { id: "c", recommended_protocol: "anthropic-messages" },
      { id: "d", recommended_protocol: "google" },
    ];
    expect(deriveDshRoutes(models, details)).toEqual([
      { route_key: "cRouterChat", api: "openai-completions", modelIds: ["a"] },
      { route_key: "cRouterGemini", api: "google-generative-ai", modelIds: ["d"] },
      { route_key: "cRouterMsg", api: "anthropic-messages", modelIds: ["c"] },
      { route_key: "cRouterResp", api: "openai-responses", modelIds: ["b"] },
    ]);
    // No details at all falls back to the OpenAI chat route.
    expect(deriveDshRoutes([{ id: "a" }], undefined)).toEqual([
      { route_key: "cRouterChat", api: "openai-completions", modelIds: ["a"] },
    ]);
  });

  it("round-trips a draft through the wire shape", () => {
    const draft = defaultDshDraft(state(), null, []);
    draft.models = [emptyDshModelDraft("model-a")];
    draft.models[0].context_window = "1000";
    draft.models[0].max_tokens = "100";
    draft.models[0].name = " Model A ";
    const built = buildDshConfig(draft);
    expect(built.models[0]).toEqual({
      id: "model-a",
      name: "Model A",
      context_window: 1000,
      max_tokens: 100,
      input: ["text"],
    });
    expect(dshModelDraftFromConfig(built.models[0]).name).toBe("Model A");
    expect(buildDshModel(emptyDshModelDraft("model-a"))).toEqual({
      id: "model-a",
      context_window: 0,
      max_tokens: 0,
      input: ["text"],
    });
  });
});

describe("normalizeDshConfig", () => {
  it("ignores profile, model, and modality ordering", () => {
    const left = config({
      profiles: ["headless", "desktop"],
      models: [
        { id: "b", context_window: 2, max_tokens: 2, input: ["image", "text"] },
        { id: "a", context_window: 1, max_tokens: 1, input: ["text"] },
      ],
    });
    const right = config({
      profiles: ["desktop", "headless"],
      models: [
        { id: "a", context_window: 1, max_tokens: 1, input: ["text"] },
        { id: "b", context_window: 2, max_tokens: 2, input: ["text", "image"] },
      ],
    });
    expect(normalizeDshConfig(left)).toEqual(normalizeDshConfig(right));
    expect(isDshDirty(left, right)).toBe(false);
    expect(isDshDirty(left, config())).toBe(true);
  });
});
