import {
  AgentLogo,
  agentNames,
  agentOrder,
  configurationPresentation,
  recoveryReason,
  recoveryReasons,
  type ConfigurationPresentation,
} from "./agentPresentation";
import { useI18n, type Translator } from "./i18n";
import {
  sanitizeSensitiveText,
  type AgentDetection,
  type AgentId,
  type AgentState,
} from "./ipc";

interface AgentTargetPickerProps {
  detection: AgentDetection;
  targets: AgentId[];
  selectionCount: number;
  refreshing: boolean;
  onToggle(agent: AgentId): void;
  onCleanup(agent: AgentId): void;
  onRefresh(): void;
}

function configurationLabel(
  state: ConfigurationPresentation["state"],
  t: Translator,
) {
  switch (state) {
    case "invalid":
      return t("agents.configuration.invalid");
    case "readonly":
      return t("agents.configuration.readonly");
    case "configured":
      return t("agents.configuration.configured");
    case "create":
      return t("agents.configuration.create");
    case "ready":
      return t("agents.configuration.ready");
  }
}

function configurationGuidance(
  agent: AgentState,
  state: ConfigurationPresentation["state"],
  t: Translator,
) {
  switch (state) {
    case "invalid":
      return t(
        agent.recovery.eligible
          ? "agents.recovery.guidance.eligible"
          : "agents.recovery.guidance.ineligible",
      );
    case "readonly":
      return t("agents.guidance.readonly");
    case "configured":
      return t("agents.guidance.configured");
    case "create":
    case "ready":
      return t("agents.guidance.ready");
  }
}

/**
 * Step 2: choose which Agents receive the models picked in step 1. Cleanup
 * stays its own entry and is never part of the write transaction.
 */
export function AgentTargetPicker({
  detection,
  targets,
  selectionCount,
  refreshing,
  onToggle,
  onCleanup,
  onRefresh,
}: AgentTargetPickerProps) {
  const { t } = useI18n();
  const byAgent = new Map(
    detection.agents.map((agent) => [agent.agent, agent]),
  );

  return (
    <>
      <div className="agent-toolbar">
        <p className="agent-overview__stale" role="note">
          {t("agents.wizard.applyTo", { count: selectionCount })}
        </p>
        <button
          type="button"
          className="text-button"
          disabled={refreshing}
          onClick={onRefresh}
        >
          {t(
            refreshing
              ? "agents.overview.refreshing"
              : "agents.overview.refresh",
          )}
        </button>
      </div>
      <ul className="agent-card-grid" aria-label={t("agents.heading")}>
        {agentOrder.map((id) => {
          const agent = byAgent.get(id);
          if (!agent) return null;
          const configuration = configurationPresentation(agent);
          const reasons = recoveryReasons(agent);
          const selectable = configuration.action !== "disabled";
          const selected = targets.includes(id);

          return (
            <li className="agent-card" key={id}>
              <div className="agent-card__head">
                <AgentLogo agent={id} />
                <h3>{agentNames[id]}</h3>
              </div>
              <div className="agent-card__states">
                <span
                  className={`agent-state agent-state--configuration agent-state--${configuration.state}`}
                  aria-label={`${t("agents.stage.configure")}: ${configurationLabel(configuration.state, t)}`}
                >
                  {configurationLabel(configuration.state, t)}
                </span>
              </div>
              <p className="agent-card__guidance">
                {configurationGuidance(agent, configuration.state, t)}
              </p>
              <details className="agent-card__details">
                <summary>{t("agents.card.details")}</summary>
                <p
                  className="agent-card__config-path"
                  title={sanitizeSensitiveText(agent.path)}
                >
                  {sanitizeSensitiveText(agent.path)}
                </p>
                {configuration.state === "invalid" && (
                  <ul className="agent-recovery-reasons">
                    {(reasons.length ? reasons : [""]).map((reason) => (
                      <li key={reason || "unknown"}>
                        {recoveryReason(reason, t)}
                      </li>
                    ))}
                  </ul>
                )}
              </details>
              <div className="agent-card__actions">
                <label className="agent-card__apply">
                  <input
                    type="checkbox"
                    id={`agent-${id}-apply`}
                    aria-label={t("agents.wizard.applyFor", {
                      agent: agentNames[id],
                    })}
                    checked={selected}
                    disabled={!selectable || refreshing}
                    onChange={() => onToggle(id)}
                  />
                  {t("agents.wizard.apply")}
                </label>
                {agent.cleanup.managed && agent.cleanup.available && (
                  <button
                    type="button"
                    id={`agent-${id}-cleanup`}
                    className="agent-card__action text-button agent-cleanup-action"
                    disabled={refreshing}
                    onClick={() => onCleanup(id)}
                  >
                    {t("agents.cleanup.action", { agent: agentNames[id] })}
                  </button>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </>
  );
}
