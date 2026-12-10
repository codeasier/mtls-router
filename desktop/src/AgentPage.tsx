import { useCallback, useEffect, useRef, useState } from "react";

import { AgentCleanupPanel } from "./AgentCleanupPanel";
import { AgentWizard, type AgentWizardGuardState } from "./AgentWizard";
import { completeAgentDetection } from "./agentPresentation";
import { useI18n } from "./i18n";
import type { AgentDetection, AgentId, DesktopApi } from "./ipc";

export type LeaveDecision = "allow" | "confirm" | "block";
export type LeaveGuard = () => LeaveDecision;

export interface AgentPageProps {
  api: DesktopApi;
  onNavigateToApiKeys(): void;
  onRequestLeave?(action: () => void): void;
  onDirtyChange?(dirty: boolean): void;
  registerLeaveGuard?(guard: LeaveGuard | null): void;
}

const requestLeaveDirectly = (action: () => void) => action();
const ignoreDirtyChange = () => undefined;
const ignoreLeaveGuard = () => undefined;

function requireCompleteDetection(value: AgentDetection) {
  const complete = completeAgentDetection(value);
  if (!complete) throw { code: "AGENT_DETECT_FAILED" };
  return complete;
}

/**
 * Agents page shell: the model-first wizard plus the independent cleanup entry.
 * The wizard reports dirtiness and busyness; cleanup keeps its own guard.
 */
export function AgentPage({
  api,
  onNavigateToApiKeys,
  onRequestLeave = requestLeaveDirectly,
  onDirtyChange = ignoreDirtyChange,
  registerLeaveGuard = ignoreLeaveGuard,
}: AgentPageProps) {
  const { t } = useI18n();
  const [detection, setDetection] = useState<AgentDetection | null>(null);
  const [cleanupTarget, setCleanupTarget] = useState<AgentId | null>(null);
  const [, setIssue] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const guardStateRef = useRef<AgentWizardGuardState>({
    dirty: false,
    busy: false,
  });
  const cleanupBusyRef = useRef(false);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const restoreFocusRef = useRef<AgentId | null>(null);
  const detectionGenerationRef = useRef(0);

  const refreshDetection = useCallback(async () => {
    const generation = ++detectionGenerationRef.current;
    const value = requireCompleteDetection(await api.detectAgents());
    if (generation !== detectionGenerationRef.current)
      throw { code: "REQUEST_SUPERSEDED" };
    setDetection(value);
    return value;
  }, [api]);

  useEffect(() => {
    let active = true;
    void Promise.resolve()
      .then(() => {
        if (!active) throw { code: "REQUEST_CANCELLED" };
        setLoading(true);
        setIssue(null);
        return refreshDetection();
      })
      .catch(() => {
        if (active) setIssue("AGENT_DETECT_FAILED");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
      detectionGenerationRef.current += 1;
    };
  }, [refreshDetection]);

  useEffect(() => {
    if (cleanupTarget) {
      registerLeaveGuard(() => (cleanupBusyRef.current ? "block" : "allow"));
    } else {
      registerLeaveGuard(() => {
        if (guardStateRef.current.busy) return "block";
        return guardStateRef.current.dirty ? "confirm" : "allow";
      });
    }
    return () => {
      registerLeaveGuard(null);
      guardStateRef.current = { dirty: false, busy: false };
      cleanupBusyRef.current = false;
      onDirtyChange(false);
    };
  }, [cleanupTarget, onDirtyChange, registerLeaveGuard]);

  useEffect(() => {
    const restore = restoreFocusRef.current;
    if (cleanupTarget || loading || !detection || !restore) return;
    restoreFocusRef.current = null;
    const action = document.getElementById(`agent-${restore}-apply`);
    if (action instanceof HTMLInputElement && !action.disabled) action.focus();
    else headingRef.current?.focus();
  }, [cleanupTarget, detection, loading]);

  function leaveCleanup() {
    if (!cleanupTarget) return;
    const previous = cleanupTarget;
    onRequestLeave(() => {
      restoreFocusRef.current = previous;
      setCleanupTarget(null);
    });
  }

  async function completeCleanup() {
    if (!cleanupTarget) return;
    const previous = cleanupTarget;
    restoreFocusRef.current = previous;
    try {
      await refreshDetection();
    } catch {
      setIssue("AGENT_DETECT_FAILED");
    } finally {
      setCleanupTarget(null);
    }
  }

  return (
    <section className="agents-workbench" aria-labelledby="agents-heading">
      <header className="agents-workbench__header">
        <div>
          <p className="overline">{t("agents.overline")}</p>
          <h2 ref={headingRef} id="agents-heading" tabIndex={-1}>
            {t("agents.heading")}
          </h2>
        </div>
      </header>
      {cleanupTarget ? (
        <AgentCleanupPanel
          api={api}
          agent={cleanupTarget}
          onBack={leaveCleanup}
          onBusyChange={(busy) => {
            cleanupBusyRef.current = busy;
          }}
          onComplete={() => void completeCleanup()}
        />
      ) : (
        <>
          <AgentWizard
            api={api}
            onCleanup={setCleanupTarget}
            onNavigateToApiKeys={onNavigateToApiKeys}
            onGuardStateChange={(state) => {
              guardStateRef.current = state;
              // Native quit routes through the live wizard guard: only an
              // unsaved draft or a running operation needs the app to ask.
              onDirtyChange(state.dirty || state.busy);
            }}
            onDirtyChange={() => undefined}
            onReloaded={setDetection}
          />
        </>
      )}
    </section>
  );
}
