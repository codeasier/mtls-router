import { fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AgentPage, type LeaveGuard } from "./AgentPage";
import type { AgentDetection } from "./ipc";
import { createMockApi } from "./test/api";
import { renderWithI18n } from "./test/render";

vi.mock("./AgentPanel", () => ({
  AgentPanel: ({
    target,
    onBack,
    onGuardStateChange,
    onReloaded,
    onPhaseChange,
  }: {
    target: string;
    onBack(): void;
    onGuardStateChange(state: { dirty: boolean; busy: boolean }): void;
    onReloaded(detection: AgentDetection): void;
    onPhaseChange?(state: { kind: string; hasResult: boolean }): void;
  }) => (
    <div aria-label={`panel-${target}`}>
      <button onClick={() => onGuardStateChange({ dirty: true, busy: false })}>
        make dirty
      </button>
      <button onClick={() => onGuardStateChange({ dirty: false, busy: true })}>
        make busy
      </button>
      <button
        onClick={() =>
          onPhaseChange?.({ kind: "previewing", hasResult: false })
        }
      >
        report preview
      </button>
      <button
        onClick={() => onPhaseChange?.({ kind: "writing", hasResult: false })}
      >
        report write
      </button>
      <button
        onClick={() =>
          onPhaseChange?.({ kind: "reload-failed", hasResult: true })
        }
      >
        report result
      </button>
      <button
        onClick={() =>
          onReloaded({
            agents: detection.agents.map((agent) => ({
              ...agent,
              path: `/reloaded/${agent.agent}`,
            })),
          })
        }
      >
        report reload
      </button>
      <button onClick={onBack}>panel back</button>
    </div>
  ),
}));

vi.mock("./AgentCleanupPanel", () => ({
  AgentCleanupPanel: ({
    agent,
    onBack,
    onBusyChange,
    onComplete,
  }: {
    agent: string;
    onBack(): void;
    onBusyChange(busy: boolean): void;
    onComplete(): void;
  }) => (
    <div aria-label={`cleanup-${agent}`}>
      <button onClick={() => onBusyChange(true)}>cleanup busy</button>
      <button onClick={() => onBusyChange(false)}>cleanup idle</button>
      <button onClick={onComplete}>cleanup finish</button>
      <button onClick={onBack}>cleanup back</button>
    </div>
  ),
}));

const detection: AgentDetection = {
  agents: [
    ...["claude", "opencode", "codex"].map((agent) => ({
      agent: agent as "claude" | "opencode" | "codex",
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
      agent: "dsh",
      name: "dsh",
      detected: true,
      command: "",
      path: "/safe/.dsh",
      auth_path: "/safe/.dsh/.credentials.yaml",
      format: "yaml",
      exists: true,
      writable: true,
      configured: true,
      invalid: false,
      recovery: { eligible: false, files: [] },
      cleanup: { managed: true, available: true, reason: null },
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
            configured: true,
            invalid: false,
          },
        ],
      },
    },
  ],
};

function setup() {
  const api = createMockApi({
    detectAgents: vi.fn().mockResolvedValue(detection),
  });
  let guard: LeaveGuard | null = null;
  const onRequestLeave = vi.fn((action: () => void) => action());
  const onDirtyChange = vi.fn();
  renderWithI18n(
    <AgentPage
      api={api}
      onNavigateToApiKeys={vi.fn()}
      onRequestLeave={onRequestLeave}
      onDirtyChange={onDirtyChange}
      registerLeaveGuard={(next) => {
        guard = next;
      }}
    />,
  );
  return { api, onRequestLeave, onDirtyChange, getGuard: () => guard };
}

describe("AgentPage", () => {
  it("shows overview detection status without decorative protocol badges", async () => {
    const pending = new Promise<AgentDetection>(() => undefined);
    const api = createMockApi({
      detectAgents: vi.fn(() => pending),
    });
    const { container } = renderWithI18n(
      <AgentPage
        api={api}
        onNavigateToApiKeys={vi.fn()}
        onRequestLeave={(action) => action()}
        onDirtyChange={vi.fn()}
        registerLeaveGuard={() => undefined}
      />,
    );

    const status = screen.getByRole("status");
    expect(status).toHaveTextContent("检测中...");
    expect(status.textContent).not.toMatch(/\b(?:GET|TX)\b/);
    expect(container.querySelector(".instrument__dial")).toBeNull();
  });

  it("keeps the overview detection-only and lets AgentPanel own discovery", async () => {
    const { api } = setup();
    await screen.findByText("/safe/claude/config");
    expect(api.discoverModels).not.toHaveBeenCalled();

    fireEvent.click(
      screen.getByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    expect(screen.getByLabelText("panel-claude")).toBeVisible();
    expect(api.discoverModels).not.toHaveBeenCalled();
  });

  it("runs the wizard on one page and marks the current step", async () => {
    setup();
    const steps = await screen.findByRole("list", {
      name: "Agent 配置向导步骤",
    });
    expect(steps.querySelectorAll("li")).toHaveLength(5);
    expect(
      steps.querySelector('li[aria-current="step"]')?.textContent,
    ).toContain("选择");

    fireEvent.click(
      screen.getByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    // Same page: the panel opens in place and the stepper follows it.
    expect(screen.getByLabelText("panel-claude")).toBeVisible();
    expect(
      screen.getByRole("heading", { name: "模型配置工作台" }),
    ).toBeVisible();
    expect(
      screen
        .getByRole("list", { name: "Agent 配置向导步骤" })
        .querySelector('li[aria-current="step"]')?.textContent,
    ).toContain("配置");
  });

  it("follows the panel phase through preview, write, and result", async () => {
    setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    const current = () =>
      screen
        .getByRole("list", { name: "Agent 配置向导步骤" })
        .querySelector('li[aria-current="step"]')?.textContent ?? "";

    fireEvent.click(screen.getByRole("button", { name: "report preview" }));
    expect(current()).toContain("预览");
    fireEvent.click(screen.getByRole("button", { name: "report write" }));
    expect(current()).toContain("写入");
    fireEvent.click(screen.getByRole("button", { name: "report result" }));
    expect(current()).toContain("结果");
  });

  it("returns to agent selection from the stepper through the guard", async () => {
    const { onRequestLeave } = setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "选择" }));

    expect(onRequestLeave).toHaveBeenCalledOnce();
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: /编辑 Claude Code 配置/ }),
      ).toHaveFocus(),
    );
  });

  it("keeps cleanup as a separate entry without wizard steps", async () => {
    setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /清理 OpenCode 托管配置/ }),
    );
    expect(screen.getByLabelText("cleanup-opencode")).toBeVisible();
    expect(
      screen.queryByRole("list", { name: "Agent 配置向导步骤" }),
    ).toBeNull();
  });

  it("registers panel dirtiness as the leave guard", async () => {
    const { getGuard, onDirtyChange } = setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    expect(getGuard()?.()).toBe("allow");
    fireEvent.click(screen.getByRole("button", { name: "make dirty" }));
    expect(getGuard()?.()).toBe("confirm");
    expect(onDirtyChange).toHaveBeenLastCalledWith(true);
    fireEvent.click(screen.getByRole("button", { name: "make busy" }));
    expect(getGuard()?.()).toBe("block");
  });

  it("routes Back through the guard and restores focus to the card action", async () => {
    const { onRequestLeave } = setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "panel back" }));

    expect(onRequestLeave).toHaveBeenCalledOnce();
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: /编辑 Claude Code 配置/ }),
      ).toHaveFocus(),
    );
  });

  it("uses successful panel reload detection when returning to overview", async () => {
    setup();
    fireEvent.click(
      await screen.findByRole("button", { name: /编辑 Claude Code 配置/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "report reload" }));
    fireEvent.click(screen.getByRole("button", { name: "panel back" }));

    expect(await screen.findByText("/reloaded/claude")).toBeVisible();
  });

  it("keeps cleanup independent, blocks only while busy, and restores focus", async () => {
    const { getGuard, onDirtyChange } = setup();
    fireEvent.click(
      await screen.findByRole("button", {
        name: "清理 OpenCode 托管配置",
      }),
    );
    expect(screen.getByLabelText("cleanup-opencode")).toBeVisible();
    expect(getGuard()?.()).toBe("allow");
    expect(onDirtyChange).not.toHaveBeenCalledWith(true);

    fireEvent.click(screen.getByRole("button", { name: "cleanup busy" }));
    expect(getGuard()?.()).toBe("block");
    fireEvent.click(screen.getByRole("button", { name: "cleanup idle" }));
    expect(getGuard()?.()).toBe("allow");
    fireEvent.click(screen.getByRole("button", { name: "cleanup back" }));

    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "清理 OpenCode 托管配置" }),
      ).toHaveFocus(),
    );
  });

  it("refreshes only after explicit cleanup finish and falls back to configure focus", async () => {
    const refreshed: AgentDetection = {
      agents: detection.agents.map((agent) =>
        agent.agent === "opencode"
          ? {
              ...agent,
              cleanup: {
                managed: false,
                available: false,
                reason: "not_managed",
              },
            }
          : agent,
      ),
    };
    const api = createMockApi({
      detectAgents: vi
        .fn()
        .mockResolvedValueOnce(detection)
        .mockResolvedValueOnce(refreshed),
    });
    renderWithI18n(<AgentPage api={api} onNavigateToApiKeys={vi.fn()} />);
    fireEvent.click(
      await screen.findByRole("button", {
        name: "清理 OpenCode 托管配置",
      }),
    );
    expect(api.detectAgents).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "cleanup finish" }));

    await waitFor(() => expect(api.detectAgents).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: /OpenCode/ })).toHaveFocus(),
    );
  });
});
