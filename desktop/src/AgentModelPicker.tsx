import { useState } from "react";

import { AgentCatalogUpdate } from "./AgentCatalogUpdate";
import {
  capabilitySummary,
  type ModelSelectionState,
} from "./agentModelDerivation";
import { useI18n } from "./i18n";
import type { CatalogProbeState } from "./useAgentWizardController";
import { sanitizeSensitiveText, type ModelDetails } from "./ipc";

interface AgentModelPickerProps {
  models: string[];
  details: ModelDetails[];
  selection: ModelSelectionState;
  disabled: boolean;
  probe: CatalogProbeState | null;
  droppedModels: string[];
  onToggle(model: string): void;
  onPrimary(model: string): void;
  onProbe(): void;
  onRefresh(): void;
  onAdopt(modelId: string): void;
}

function capabilityText(details: ModelDetails | undefined) {
  const summary = capabilitySummary(details);
  return {
    context: summary.context,
    output: summary.output,
    input: summary.input,
    reasoning: summary.reasoning,
    tools: summary.tools,
  };
}

/**
 * Step 1: choose the models every selected Agent will use, and which one fills
 * the single-model slots. Capabilities come from the catalog; a model without
 * details is marked unknown instead of being filled with guesses.
 */
export function AgentModelPicker({
  models,
  details,
  selection,
  disabled,
  probe,
  droppedModels,
  onToggle,
  onPrimary,
  onProbe,
  onRefresh,
  onAdopt,
}: AgentModelPickerProps) {
  const { t } = useI18n();
  const [search, setSearch] = useState("");
  const query = search.trim().toLocaleLowerCase();
  const visible = models.filter((model) =>
    model.toLocaleLowerCase().includes(query),
  );

  return (
    <div className="agent-model-picker">
      <AgentCatalogUpdate
        probe={probe}
        draftModelIds={selection.models}
        disabled={disabled}
        onProbe={onProbe}
        onRefresh={onRefresh}
        onAdopt={onAdopt}
      />

      {droppedModels.length > 0 && (
        <p className="agent-alert" role="alert">
          {t("agents.wizard.droppedModels", {
            models: droppedModels.map(sanitizeSensitiveText).join(", "),
          })}
        </p>
      )}

      <div className="agent-model-picker__header">
        <div className="agent-model-picker__title">
          <strong>{t("agents.wizard.catalogTitle")}</strong>
          <span>{t("agents.modelCount", { count: models.length })}</span>
        </div>
        <label className="agent-model-picker__search">
          <span>{t("agents.catalogSearch")}</span>
          <input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("agents.wizard.searchPlaceholder")}
          />
        </label>
      </div>

      <ul className="agent-model-list" aria-label={t("agents.wizard.models")}>
        {visible.map((model) => {
          const selected = selection.models.includes(model);
          const capability = capabilityText(
            details.find((detail) => detail.id === model),
          );
          return (
            <li
              key={model}
              className={selected ? "agent-model is-selected" : "agent-model"}
            >
              <div className="agent-model__head">
                <label className="agent-model__select">
                  <input
                    type="checkbox"
                    checked={selected}
                    disabled={disabled}
                    onChange={() => onToggle(model)}
                  />
                  <code title={sanitizeSensitiveText(model)}>
                    {sanitizeSensitiveText(model)}
                  </code>
                </label>
                <label className="agent-model__primary">
                  <input
                    type="radio"
                    name="agent-model-primary"
                    checked={selection.primary === model}
                    disabled={disabled || !selected}
                    onChange={() => onPrimary(model)}
                  />
                  {t("agents.wizard.primary")}
                </label>
              </div>
              <ul className="agent-model__capabilities">
                <li>
                  {t("agents.wizard.context")}:{" "}
                  {capability.context ?? t("agents.capability.unknownShort")}
                </li>
                <li>
                  {t("agents.wizard.output")}:{" "}
                  {capability.output ?? t("agents.capability.unknownShort")}
                </li>
                <li>
                  {t("agents.wizard.input")}:{" "}
                  {capability.input
                    ? capability.input.join(", ")
                    : t("agents.capability.unknownShort")}
                </li>
                <li>
                  {t("agents.wizard.reasoning")}:{" "}
                  {capability.reasoning === null
                    ? t("agents.capability.unknownShort")
                    : String(capability.reasoning)}
                </li>
                <li>
                  {t("agents.wizard.tools")}:{" "}
                  {capability.tools === null
                    ? t("agents.capability.unknownShort")
                    : String(capability.tools)}
                </li>
                <li>
                  {t("agents.wizard.protocol")}:{" "}
                  {details.find((detail) => detail.id === model)
                    ?.recommended_protocol ??
                    details.find((detail) => detail.id === model)
                      ?.protocols?.[0] ??
                    t("agents.capability.unknownShort")}
                </li>
              </ul>
            </li>
          );
        })}
      </ul>

      {selection.models.length === 0 && (
        <p className="agent-model-picker__empty" role="note">
          {t("agents.wizard.pickModels")}
        </p>
      )}
    </div>
  );
}
