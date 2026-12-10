import { useEffect, useEffectEvent, useRef, useState } from "react";

import { AgentConfigFields } from "./AgentConfigFields";
import { AgentDshFields } from "./AgentDshFields";
import { AgentModelPicker } from "./AgentModelPicker";
import { AgentPreviewPane } from "./AgentPreviewPane";
import { AgentTargetPicker } from "./AgentTargetPicker";
import { agentNames } from "./agentPresentation";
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
  backLabel,
  nextLabel,
  nextDisabled,
  onBack,
  onNext,
}: {
  backLabel?: string;
  nextLabel: string;
  nextDisabled: boolean;
  onBack?: () => void;
  onNext: () => void;
}) {
  return (
    <div className="agent-wizard__footer">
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

  const configSections =
    controller.targetStates.map((target) => {
      if (target.agent === "dsh") {
        return controller.dshDraft ? (
          <section className="model-agent-panel" key="dsh">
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
        <section className="model-agent-panel" key={target.agent}>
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
            onChange={controller.setConfig}
            onDraftStateChange={controller.setDraftState}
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
            onPrimary={controller.setPrimary}
            onProbe={() => void controller.probeCatalog()}
            onAdopt={controller.adoptCatalogValues}
          />
          <StepFooter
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
          <p className="source-note" role="note">
            {t("agents.wizard.selectedSummary", {
              models: controller.selection.models
                .map(sanitizeSensitiveText)
                .join(", "),
              primary: controller.selection.primary
                ? sanitizeSensitiveText(controller.selection.primary)
                : t("agents.wizard.noPrimary"),
              agents: controller.targets
                .map((agent) => agentNames[agent])
                .join(", "),
            })}
          </p>
          {configSections}
          {controller.draftState.error && (
            <p className="validation-path" role="alert">
              {controller.draftState.error}
            </p>
          )}
          <div className="config-actions agent-panel__actions">
            <button
              type="button"
              className="text-button"
              disabled={!controller.operations.preview}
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
