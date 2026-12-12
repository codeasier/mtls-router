import { describe, expect, it } from "vitest";

import { claudeProtocolStatus, rankClaudeModels } from "./claudeModelRanking";
import type { ModelDetails } from "./ipc";

function detail(
  id: string,
  score: number | undefined,
  protocols = ["anthropic-messages"],
): ModelDetails {
  return { id, protocols, capability_score: score };
}

describe("Claude protocol and score ranking", () => {
  it("honors explicit denial and never assumes conversion", () => {
    const result = rankClaudeModels(
      ["legacy", "denied", "converted"],
      [
        detail("legacy", 99, ["openai-chat"]),
        { ...detail("denied", 98), accepted_protocols: [] },
        {
          id: "converted",
          accepted_protocols: ["anthropic-messages"],
          capability_score: 90,
        },
      ],
    );
    expect(result.candidates.map((item) => item.protocol)).toEqual([
      "unknown",
      "unsupported",
      "supported",
    ]);
    expect(result.mapping?.primary).toBe("converted");
  });

  it("skips ineligible higher scores before assigning all tiers", () => {
    const result = rankClaudeModels(
      ["a", "b", "c"],
      [
        detail("a", 99, ["openai-chat"]),
        {
          ...detail("b", 90, ["openai-chat", "anthropic-messages"]),
          recommended_protocol: "openai-chat",
        },
        detail("c", 80),
      ],
    );
    expect(result.mapping).toEqual({
      primary: "b",
      fable: "b",
      opus: "c",
      sonnet: "c",
      haiku: "c",
    });
  });

  it("stably ranks ties and reuses only the lowest eligible tier", () => {
    const details = [
      detail("a", 90),
      detail("b", 90),
      detail("c", 80),
      detail("d", 0),
      detail("e", 100),
    ];
    expect(rankClaudeModels(["b", "a", "c", "d"], details).mapping).toEqual({
      primary: "b",
      fable: "b",
      opus: "a",
      sonnet: "c",
      haiku: "d",
    });
    expect(rankClaudeModels(["a"], details).mapping).toEqual({
      primary: "a",
      fable: "a",
      opus: "a",
      sonnet: "a",
      haiku: "a",
    });
  });

  it("requires handling of eligible unknown scores and never guesses protocol support", () => {
    const details = [
      detail("known", 75),
      detail("unknown", undefined),
      { id: "missing", recommended_protocol: "anthropic-messages" },
    ];
    const pending = rankClaudeModels(["unknown", "known", "missing"], details);
    expect(pending.mapping).toBeNull();
    expect(pending.unhandled.map((candidate) => candidate.id)).toEqual([
      "unknown",
    ]);
    expect(
      rankClaudeModels(["unknown", "known"], details, new Set(["unknown"]))
        .mapping?.primary,
    ).toBe("known");
    expect(claudeProtocolStatus(details[2])).toBe("unknown");
    expect(
      claudeProtocolStatus({
        id: "bad",
        protocols: ["anthropic-messages", 1] as string[],
      }),
    ).toBe("unknown");
  });
});
