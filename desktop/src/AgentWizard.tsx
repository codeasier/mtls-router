import { useEffect, useEffectEvent, useRef, useState } from "react";

import {
  AgentConfigFields,
  type AgentConfigDraftState,
} from "./AgentConfigFields";
import { AgentDshFields } from "./AgentDshFields";
import { AgentModelPicker } from "./AgentModelPicker";
import { AgentPreviewPane } from "./AgentPreviewPane";
import { AgentTargetPicker } from "./AgentTargetPicker";
import { AgentLogo, agentNames } from "./agentPresentation";
import type { EditableStep, WizardStep } from "./agentWizardState";
import { useI18n } from "./i18n";
import {
  sanitizeSensitiveText,
  type AgentDetection,
  type AgentId,
  type DesktopApi,
} from "./ipc";
import {
  useAgentWizardController,
  type AgentWizardController,
} from "./useAgentWizardController";

export interface AgentWizardGuardState {
  dirty: boolean;
  busy: boolean;
}

interface AgentWizardProps {
  api: DesktopApi;
  onCleanup(agent: AgentId): void;
  onNavigateToApiKeys(): void;
  onGuardStateChange?(state: AgentWizardGuardState): void;
  onDirtyChange?(dirty: boolean): void;
  onReloaded?(detection: AgentDetection): void;
}

const WIZARD_STEPS = [
  ["models", "agents.stage.models"],
  ["agents", "agents.stage.agents"],
  ["configure", "agents.stage.configure"],
  ["preview", "agents.stage.preview"],
  ["write", "agents.stage.write"],
  ["result", "agents.stage.result"],
] as const satisfies readonly (readonly [WizardStep, string])[];

const EDITABLE_STEPS: readonly EditableStep[] = [
  "models",
  "agents",
  "configure",
];

function phaseMessage(kind: string) {
  if (kind === "preview-loading") return "agents.panel.previewLoading" as const;
  if (kind === "writing") return "agents.executing" as const;
  if (kind === "reloading") return "agents.panel.reloading" as const;
  return "agents.discovering" as const;
}

/** Explicit step navigation; the stepper itself stays a progress indicator. */
function StepFooter({
  summary,
  backLabel,
  nextLabel,
  nextDisabled,
  onBack,
  onNext,
}: {
  backLabel?: string;
  summary?: string;
  nextLabel: string;
  nextDisabled: boolean;
  onBack?: () => void;
  onNext: () => void;
}) {
  return (
    <div className="agent-wizard__footer">
      {summary && <strong aria-live="polite">{summary}</strong>}
      {backLabel && onBack && (
        <button type="button" className="text-button" onClick={onBack}>
          {backLabel}
        </button>
      )}
      <button
        type="button"
        className="control-button"
        disabled={nextDisabled}
        onClick={onNext}
      >
        {nextLabel}
      </button>
    </div>
  );
}

function ReadonlyNotice({
  controller,
  onNavigateToApiKeys,
}: {
  controller: AgentWizardController;
  onNavigateToApiKeys(): void;
}) {
  const { t } = useI18n();
  if (controller.phase.kind !== "readonly") return null;
  const reason = controller.phase.reason;
  if (reason.kind === "credential") {
    return (
      <div className="agent-alert" role="alert">
        <span>{t("agents.issue.credential.notFound")}</span>{" "}
        <button
          type="button"
          className="text-button"
          onClick={onNavigateToApiKeys}
        >
          {t("agents.issue.toApiKeys")}
        </button>
      </div>
    );
  }
  if (reason.kind === "catalog") {
    if (reason.code === "AGENT_DETECT_FAILED") {
      return (
        <div className="agent-alert" role="alert">
          <span>{t("agents.error.detect")}</span>
        </div>
      );
    }
    return (
      <div className="agent-alert" role="alert">
        <span>{t("agents.issue.discovery")}</span>{" "}
        <button
          type="button"
          className="text-button"
          onClick={() => void controller.refresh()}
        >
          {t("agents.overview.refresh")}
        </button>
      </div>
    );
  }
  return (
    <div className="agent-alert" role="alert">
      <span>
        {t(
          reason.kind === "not-writable"
            ? "agents.guidance.readonly"
            : "agents.recovery.guidance.ineligible",
        )}
      </span>
    </div>
  );
}

function ClaudeMappingPanel({
  controller,
  editable,
}: {
  controller: AgentWizardController;
  editable: boolean;
}) {
  const { t } = useI18n();
  const mapping = controller.claudeMapping;
  const claude = controller.config?.claude;
  if (!mapping || !claude) return null;

  const supported = mapping.candidates.filter(
    (candidate) => candidate.protocol === "supported",
  ).length;
  const unavailable = controller.flow?.existing.unavailable_models.claude ?? [];

  return (
    <section className="claude-rank" aria-label={t("agents.claudeRank.title")}>
      {!editable && (
        <div className="claude-rank__header">
          <div className="claude-rank__heading">
            <h3>{t("agents.claudeRank.title")}</h3>
            <p>{t("agents.claudeRank.intro")}</p>
          </div>
        </div>
      )}

      {editable && supported > 0 && unavailable.length > 0 && (
        <p className="claude-rank__alert" role="alert">
          {t("agents.claudeRank.oldUnavailable", {
            models: unavailable.map(sanitizeSensitiveText).join(", "),
          })}
        </p>
      )}
      {editable && supported === 0 && (
        <p className="claude-rank__alert" role="alert">
          {t("agents.claudeRank.noCandidates")}
        </p>
      )}
      {editable && mapping.unhandled.length > 0 && (
        <p className="claude-rank__alert" role="alert">
          {t("agents.claudeRank.unhandled")}
        </p>
      )}
      {editable &&
        supported > 0 &&
        mapping.invalid.map((item) => (
          <p className="claude-rank__alert" role="alert" key={item.role}>
            {t("agents.claudeRank.invalid", {
              role: item.role,
              model: sanitizeSensitiveText(
                item.model || t("agents.claudeRank.missing"),
              ),
              reason: t(
                item.reason === "unselected"
                  ? "agents.claudeRank.unselected"
                  : item.reason === "unsupported"
                    ? "agents.claudeRank.unsupported"
                    : item.reason === "unknown"
                      ? "agents.claudeRank.protocolUnknown"
                      : "agents.claudeRank.missing",
              ),
            })}
          </p>
        ))}

      {!editable && (
        <dl className="claude-rank__roles">
          {(["primary", "opus", "sonnet", "haiku", "fable"] as const).map(
            (role) => {
              const value = claude[role];
              const inherited = value && "inherit_primary" in value;
              const model = value
                ? inherited
                  ? claude.primary.model
                  : "model" in value
                    ? value.model
                    : ""
                : "";
              const score = mapping.candidates.find(
                (candidate) => candidate.id === model,
              )?.score;
              const source = inherited
                ? t("agents.claudeRank.inherit")
                : controller.claudeManualFields.includes(role)
                  ? t("agents.claudeRank.manual")
                  : t("agents.claudeRank.auto");
              return (
                <div className="claude-rank__role" key={role}>
                  <dt>{t(`agents.claudeRank.roleLabel.${role}`)}</dt>
                  <dd className="claude-rank__model">
                    {value
                      ? sanitizeSensitiveText(
                          model || t("agents.claudeRank.missing"),
                        )
                      : t("agents.claudeRank.disabled")}
                  </dd>
                  {value && (
                    <dd className="claude-rank__meta">
                      {source} ·{" "}
                      {t("agents.claudeRank.score", {
                        score: score ?? t("agents.claudeRank.unknown"),
                      })}
                    </dd>
                  )}
                </div>
              );
            },
          )}
        </dl>
      )}

      {editable && (
        <details
          className="claude-rank__details"
          open={mapping.unhandled.length > 0 || undefined}
        >
          <summary>
            {t("agents.claudeRank.details", {
              supported,
              total: mapping.candidates.length,
            })}
          </summary>
          <p className="claude-rank__explanation">
            {t("agents.claudeRank.note")} {t("agents.claudeRank.fable")}
          </p>
          <ul className="claude-rank__candidates">
            {mapping.candidates.map((candidate) => (
              <li className="claude-rank__candidate" key={candidate.id}>
                <code>{sanitizeSensitiveText(candidate.id)}</code>
                <span
                  className={`claude-rank__status claude-rank__status--${candidate.protocol}`}
                >
                  {t(
                    candidate.protocol === "supported"
                      ? candidate.native
                        ? "agents.claudeRank.supported"
                        : "agents.claudeRank.converted"
                      : candidate.protocol === "unsupported"
                        ? "agents.claudeRank.unsupported"
                        : "agents.claudeRank.protocolUnknown",
                  )}
                </span>
                <span className="claude-rank__score">
                  {t("agents.claudeRank.score", {
                    score: candidate.score ?? t("agents.claudeRank.unknown"),
                  })}
                </span>
                {candidate.protocol === "supported" &&
                  candidate.score === null && (
                    <label className="claude-rank__exclude">
                      <input
                        type="checkbox"
                        checked={controller.claudeExcluded.includes(
                          candidate.id,
                        )}
                        onChange={() =>
                          controller.toggleClaudeExcluded(candidate.id)
                        }
                        disabled={!controller.operations.edit}
                      />
                      {t("agents.claudeRank.exclude", {
                        model: sanitizeSensitiveText(candidate.id),
                      })}
                    </label>
                  )}
              </li>
            ))}
          </ul>
          <p className="claude-rank__explanation">
            {t("agents.claudeRank.applyAutomaticNote")}
          </p>
        </details>
      )}
    </section>
  );
}

export function AgentWizard({
  api,
  onCleanup,
  onNavigateToApiKeys,
  onGuardStateChange = () => undefined,
  onDirtyChange = () => undefined,
}: AgentWizardProps) {
  const { t } = useI18n();
  const controller = useAgentWizardController({ api, onDirtyChange });
  const reportGuardState = useEffectEvent(onGuardStateChange);
  const [resetToken, setResetToken] = useState(0);
  const [activeAgent, setActiveAgent] = useState<AgentId | null>(null);
  const agentDraftStates = useRef<
    Partial<Record<AgentId, AgentConfigDraftState>>
  >({});
  const configureRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    reportGuardState({ dirty: controller.dirty, busy: controller.busy });
  }, [controller.dirty, controller.busy]);

  const source = controller.flow ?? null;
  const restrictedDiscovery = source
    ? {
        ...source,
        models: controller.selection.models,
        model_details: controller.details,
      }
    : null;
  const dshState = controller.detection?.agents.find(
    (agent) => agent.agent === "dsh",
  )?.dsh;
  const busy = controller.busy;
  const editing = controller.phase.kind === "editing";
  const displayedAgent =
    activeAgent && controller.targets.includes(activeAgent)
      ? activeAgent
      : controller.targets.includes("claude")
        ? "claude"
        : controller.targets[0];
  const previewReasons: string[] = [];
  const { phase, claudeMapping, draftState } = controller;
  if (!controller.operations.preview) {
    previewReasons.push(
      phase.kind === "editing" && phase.refresh.kind === "checking"
        ? t("agents.catalog.checking")
        : phase.kind === "editing" && phase.refresh.kind === "conflict"
          ? t("agents.panel.refreshConflict")
          : t("agents.error.preview"),
    );
  }
  if (draftState.error) {
    previewReasons.push(
      draftState.error.endsWith(": context_conflict")
        ? t("agents.error.config.contextConflict")
        : draftState.error,
    );
  }
  if (controller.dshErrors.length) previewReasons.push(t("agents.previewDsh"));
  if (claudeMapping && !claudeMapping.valid && displayedAgent !== "claude") {
    previewReasons.push(t("agents.previewClaude"));
  } else if (claudeMapping?.unhandled.length) {
    previewReasons.push(
      t("agents.previewScores", {
        models: claudeMapping.unhandled
          .map(({ id }) => sanitizeSensitiveText(id))
          .join(", "),
      }),
    );
  }
  if (displayedAgent === "claude" && claudeMapping?.invalid.length) {
    previewReasons.push(
      t("agents.previewRoles", {
        roles: claudeMapping.invalid.map(({ role }) => role).join(", "),
      }),
    );
  }
  function reportAgentDraft(agent: AgentId, state: AgentConfigDraftState) {
    agentDraftStates.current[agent] = state;
    const states = Object.values(agentDraftStates.current);
    controller.setDraftState({
      error: states.find((item) => item.error)?.error ?? "",
      hasLocalDraft: states.some((item) => item.hasLocalDraft),
    });
  }

  const configSections =
    controller.targetStates.map((target) => {
      if (target.agent === "dsh") {
        return controller.dshDraft ? (
          <section
            className="model-agent-panel"
            key="dsh"
            hidden={displayedAgent !== "dsh"}
          >
            <h3>{agentNames.dsh}</h3>
            <AgentDshFields
              draft={controller.dshDraft}
              errors={controller.dshErrors}
              state={dshState}
              models={controller.selection.models}
              details={controller.details}
              disabled={!controller.operations.edit}
              onChange={controller.setDshDraft}
            />
          </section>
        ) : null;
      }
      if (!restrictedDiscovery || !controller.config) return null;
      return (
        <section
          className={`agent-wizard__agent-section agent-wizard__agent-section--${target.agent}`}
          key={target.agent}
          hidden={displayedAgent !== target.agent}
        >
          <AgentConfigFields
            target={target}
            discovery={restrictedDiscovery}
            config={controller.config}
            disabled={!controller.operations.edit}
            resetToken={resetToken}
            hideCatalog
            hideModelPicker
            selectedAgents={controller.targets}
            capabilityDetails={controller.details}
            primaryModel={controller.selection.primary}
            claudeManualFields={controller.claudeManualFields}
            claudeRoleAction={
              target.agent === "claude" ? (
                <button
                  type="button"
                  className="control-button claude-workbench__assign"
                  disabled={!controller.canAutoAssignClaude}
                  onClick={controller.autoAssignClaude}
                >
                  {t("agents.claudeRank.applyAutomatic")}
                </button>
              ) : undefined
            }
            onChange={controller.setConfig}
            onDraftStateChange={(state) =>
              reportAgentDraft(target.agent, state)
            }
          />
        </section>
      );
    }) ?? null;

  return (
    <div className="agent-wizard">
      <ol className="agent-wizard-steps" aria-label={t("agents.wizard.steps")}>
        {WIZARD_STEPS.map(([step, label]) => {
          const current = controller.step === step;
          const editable = (EDITABLE_STEPS as readonly string[]).includes(step);
          const reachable =
            editable &&
            editing &&
            (step !== "configure" || controller.targets.length > 0);
          return (
            <li
              key={step}
              className={current ? "is-current" : undefined}
              aria-current={current ? "step" : undefined}
            >
              {reachable ? (
                <button
                  type="button"
                  className="agent-wizard-steps__link"
                  onClick={() => controller.goToStep(step as EditableStep)}
                >
                  {t(label)}
                </button>
              ) : (
                t(label)
              )}
            </li>
          );
        })}
      </ol>

      {controller.issue && (
        <p
          className={`agent-alert agent-panel__notice agent-panel__notice--${controller.issue.kind}`}
          role={controller.issue.kind === "success" ? "status" : "alert"}
        >
          {controller.issue.kind === "success"
            ? t("agents.panel.writeComplete")
            : t("agents.panel.operationFailed", {
                code: sanitizeSensitiveText(controller.issue.code),
              })}
          {controller.issue.kind === "operation" &&
            [
              "MODEL_CATALOG_STALE",
              "MODEL_DISCOVERY_FAILED",
              "MODEL_RESPONSE_INVALID",
              "MODEL_CATALOG_EMPTY",
            ].includes(controller.issue.code) &&
            ` ${t("agents.claudeRank.stale")}`}
        </p>
      )}

      <ReadonlyNotice
        controller={controller}
        onNavigateToApiKeys={onNavigateToApiKeys}
      />

      {controller.phase.kind === "loading" && (
        <div className="processing-stage" role="status">
          <h3>{t("agents.detecting")}</h3>
        </div>
      )}

      {controller.phase.kind === "blocked-dirty" && (
        <div className="agent-panel__conflict" role="alert">
          <p>{t("agents.panel.refreshConflict")}</p>
          <button
            type="button"
            className="text-button"
            onClick={() => controller.resolveConflict("preserve")}
          >
            {t("agents.panel.keepDraft")}
          </button>
          <button
            type="button"
            className="control-button control-button--danger"
            onClick={() => void controller.discardBlockedDraft()}
          >
            {t("agents.panel.discard")}
          </button>
        </div>
      )}

      {editing && controller.step === "models" && (
        <>
          <AgentModelPicker
            models={controller.models}
            details={controller.details}
            selection={controller.selection}
            disabled={!controller.operations.edit}
            probe={controller.catalogProbe}
            droppedModels={controller.droppedModels}
            onToggle={controller.toggleModel}
            onSelect={controller.selectModels}
            onPrimary={controller.setPrimary}
            onProbe={() => void controller.probeCatalog()}
            onRefresh={() => void controller.refresh()}
            onAdopt={controller.adoptCatalogValues}
          />
          <StepFooter
            summary={`${t("agents.claudeWorkspace.selectedModels", { count: controller.selection.models.length })} · ${t("agents.primaryModel")} ${sanitizeSensitiveText(controller.selection.primary ?? "—")}`}
            nextLabel={t("agents.wizard.next")}
            nextDisabled={controller.selection.models.length === 0}
            onNext={() => controller.goToStep("agents")}
          />
        </>
      )}

      {editing && controller.step === "agents" && controller.detection && (
        <>
          <AgentTargetPicker
            detection={controller.detection}
            targets={controller.targets}
            selectionCount={controller.selection.models.length}
            refreshing={
              controller.phase.kind === "editing" &&
              controller.phase.refresh.kind === "checking"
            }
            onToggle={controller.toggleTarget}
            onCleanup={onCleanup}
            onRefresh={() => void controller.refresh()}
          />
          <p className="agent-wizard__hint" role="note">
            {controller.targets.length === 0
              ? t("agents.wizard.pickAgents")
              : t("agents.wizard.selectedAgents", {
                  agents: controller.targets
                    .map((agent) => agentNames[agent])
                    .join(", "),
                })}
          </p>
          <StepFooter
            backLabel={t("agents.wizard.back")}
            nextLabel={t("agents.wizard.next")}
            nextDisabled={controller.targets.length === 0}
            onBack={() => controller.goToStep("models")}
            onNext={() => controller.goToStep("configure")}
          />
        </>
      )}

      {editing && controller.step === "configure" && (
        <div
          className="agent-wizard__configure"
          ref={configureRef}
          tabIndex={-1}
        >
          <div className="agent-wizard__summary" role="note">
            <span>
              {t("agents.primaryModel")}{" "}
              <strong>
                {controller.selection.primary
                  ? sanitizeSensitiveText(controller.selection.primary)
                  : t("agents.wizard.noPrimary")}
              </strong>
            </span>
            <span>
              {t("agents.claudeWorkspace.targets")}{" "}
              <strong>
                {controller.targets
                  .map((agent) => agentNames[agent])
                  .join(", ")}
              </strong>
            </span>
            <details>
              <summary>
                {t("agents.claudeWorkspace.selectedModels", {
                  count: controller.selection.models.length,
                })}
              </summary>
              <p>
                {controller.selection.models
                  .map(sanitizeSensitiveText)
                  .join(", ")}
              </p>
            </details>
          </div>
          <nav
            className="agent-wizard__agent-tabs"
            aria-label={t("agents.claudeWorkspace.agentsLabel")}
          >
            {controller.targetStates.map(({ agent }) => (
              <button
                type="button"
                key={agent}
                className={displayedAgent === agent ? "is-active" : undefined}
                aria-pressed={displayedAgent === agent}
                onClick={() => setActiveAgent(agent)}
              >
                <AgentLogo agent={agent} /> {agentNames[agent]}
                {agent === "claude" &&
                  controller.claudeMapping &&
                  !controller.claudeMapping.valid && (
                    <span aria-hidden="true"> · !</span>
                  )}
              </button>
            ))}
          </nav>
          {displayedAgent === "claude" && (
            <ClaudeMappingPanel controller={controller} editable />
          )}
          {configSections}
          {previewReasons.length > 0 && (
            <div id="preview-reasons" className="validation-path" role="alert">
              {previewReasons.map((reason) => (
                <div key={reason}>{reason}</div>
              ))}
            </div>
          )}
          <div className="config-actions agent-panel__actions">
            <button
              type="button"
              className="control-button"
              disabled={previewReasons.length > 0}
              aria-describedby={
                previewReasons.length ? "preview-reasons" : undefined
              }
              onClick={() => void controller.generatePreview()}
            >
              {t("agents.generatePreview")}
            </button>
            <button
              type="button"
              className="text-button"
              disabled={!controller.operations.edit}
              onClick={() => controller.goToStep("agents")}
            >
              {t("agents.wizard.back")}
            </button>
            <button
              type="button"
              className="text-button"
              disabled={
                !controller.operations.export ||
                Boolean(controller.draftState.error)
              }
              onClick={() => void controller.exportConfig()}
            >
              {t("agents.exportConfig")}
            </button>
          </div>
        </div>
      )}

      {(controller.step === "preview" ||
        controller.step === "write" ||
        controller.step === "result") &&
        controller.targetStates.length > 0 && (
          <div className="agent-wizard__preview">
            {controller.preview && (
              <ClaudeMappingPanel controller={controller} editable={false} />
            )}
            {busy && (
              <div className="processing-stage" role="status">
                <h3>{t(phaseMessage(controller.phase.kind))}</h3>
              </div>
            )}
            <AgentPreviewPane
              targets={controller.targetStates}
              preview={controller.preview}
              result={controller.result}
              busy={busy}
              onGenerate={() => void controller.generatePreview()}
              onBackToEdit={controller.returnToEditing}
              onWrite={(approvals) => void controller.write(approvals)}
              onCancel={controller.returnToEditing}
              onFinish={() => {
                controller.dismissResult();
                setResetToken((value) => value + 1);
              }}
            />
          </div>
        )}
    </div>
  );
}
