import { fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AgentPage, type LeaveGuard } from "./AgentPage";
import type { AgentDetection } from "./ipc";
import { createMockApi } from "./test/api";
import { renderWithI18n } from "./test/render";

vi.mock("./AgentWizard", () => ({
  AgentWizard: ({
    onCleanup,
    onGuardStateChange,
  }: {
    onCleanup(agent: string): void;
    onGuardStateChange(state: { dirty: boolean; busy: boolean }): void;
  }) => (
    <div aria-label="wizard">
      <button onClick={() => onGuardStateChange({ dirty: true, busy: false })}>
        make dirty
      </button>
      <button onClick={() => onGuardStateChange({ dirty: false, busy: true })}>
        make busy
      </button>
      <button onClick={() => onCleanup("opencode")}>open cleanup</button>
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
      configured: false,
      invalid: false,
      recovery: { eligible: false, files: [] },
      cleanup: { managed: false, available: false, reason: "not_managed" },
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
  return {
    api,
    onRequestLeave,
    onDirtyChange,
    getGuard: () => guard,
  };
}

describe("AgentPage", () => {
  it("renders the wizard in place and keeps detection out of the shell", async () => {
    const { api } = setup();
    expect(await screen.findByLabelText("wizard")).toBeVisible();
    expect(
      screen.getByRole("heading", { name: "模型配置工作台" }),
    ).toBeVisible();
    // Discovery belongs to the wizard, not to the page shell.
    expect(api.discoverModels).not.toHaveBeenCalled();
  });

  it("registers wizard dirtiness and busyness as the leave guard", async () => {
    const { getGuard, onDirtyChange } = setup();
    await screen.findByLabelText("wizard");
    expect(getGuard()?.()).toBe("allow");
    fireEvent.click(screen.getByRole("button", { name: "make dirty" }));
    expect(getGuard()?.()).toBe("confirm");
    expect(onDirtyChange).toHaveBeenLastCalledWith(true);
    fireEvent.click(screen.getByRole("button", { name: "make busy" }));
    expect(getGuard()?.()).toBe("block");
  });

  it("keeps cleanup independent, blocks only while busy, and restores focus", async () => {
    const { getGuard } = setup();
    await screen.findByLabelText("wizard");
    fireEvent.click(screen.getByRole("button", { name: "open cleanup" }));
    expect(screen.getByLabelText("cleanup-opencode")).toBeVisible();
    expect(screen.queryByLabelText("wizard")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "cleanup busy" }));
    expect(getGuard()?.()).toBe("block");
    fireEvent.click(screen.getByRole("button", { name: "cleanup idle" }));
    expect(getGuard()?.()).toBe("allow");

    fireEvent.click(screen.getByRole("button", { name: "cleanup back" }));
    await waitFor(() => expect(screen.getByLabelText("wizard")).toBeVisible());
  });

  it("keeps the wizard mounted when detection fails", async () => {
    const api = createMockApi({
      detectAgents: vi.fn().mockRejectedValue({ code: "AGENT_DETECT_FAILED" }),
    });
    renderWithI18n(
      <AgentPage
        api={api}
        onNavigateToApiKeys={vi.fn()}
        onRequestLeave={(action) => action()}
        onDirtyChange={vi.fn()}
        registerLeaveGuard={() => undefined}
      />,
    );
    // The wizard owns detection errors; the shell must not hide it or crash.
    expect(await screen.findByLabelText("wizard")).toBeVisible();
    expect(
      screen.getByRole("heading", { name: "模型配置工作台" }),
    ).toBeVisible();
  });
});
