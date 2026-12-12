import { useState } from "react";
import { AgentCatalogUpdate } from "./AgentCatalogUpdate";
import {
  capabilitySummary,
  type ModelSelectionState,
} from "./agentModelDerivation";
import { useI18n } from "./i18n";
import type { CatalogProbeState } from "./useAgentWizardController";
import { sanitizeSensitiveText as safe, type ModelDetails } from "./ipc";

interface AgentModelPickerProps {
  models: string[];
  details: ModelDetails[];
  selection: ModelSelectionState;
  disabled: boolean;
  probe: CatalogProbeState | null;
  droppedModels: string[];
  onToggle(model: string): void;
  onPrimary(model: string): void;
  onSelect(ids: string[], selected: boolean): void;
  onProbe(): void;
  onRefresh(): void;
  onAdopt(modelId: string): void;
}

export function AgentModelPicker({
  models,
  details,
  selection,
  disabled,
  probe,
  droppedModels,
  onToggle,
  onPrimary,
  onSelect,
  onProbe,
  onRefresh,
  onAdopt,
}: AgentModelPickerProps) {
  const { t } = useI18n();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState("all");
  const [multi, setMulti] = useState(false);
  const query = search.trim().toLocaleLowerCase();
  const catalog = new Map(details.map((d) => [d.id, d]));
  const selectedIds = new Set(selection.models);
  const rows = models.map((model) => {
    const detail = catalog.get(model);
    return {
      model,
      selected: selectedIds.has(model),
      protocol: detail?.recommended_protocol ?? detail?.protocols?.[0],
      caps: capabilitySummary(detail),
    };
  });
  const visible = rows.filter(({ model, selected, protocol, caps }) => {
    if (
      !model.toLocaleLowerCase().includes(query) ||
      (multi && (caps.input?.length ?? 0) < 2)
    )
      return false;
    if (filter === "chosen") return selected;
    if (filter === "unknown") return !protocol;
    return filter === "all" || protocol === filter;
  });
  const count = visible.filter((row) => row.selected).length;
  const unknown = t("agents.capability.unknownShort");
  const filters = [
    ["all", `${t("agents.pick.all")} (${models.length})`],
    ["chosen", `${t("agents.pick.chosen")} (${selection.models.length})`],
    ["openai-chat", "openai-chat"],
    ["unknown", t("agents.pick.unknown")],
  ];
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
            models: droppedModels.map(safe).join(", "),
          })}
        </p>
      )}
      <section className="model-directory">
        <div className="agent-model-picker__header">
          <strong>{t("agents.wizard.catalogTitle")}</strong>
          <div className="wizard-segments">
            {filters.map(([id, label]) => (
              <button
                type="button"
                key={id}
                aria-pressed={filter === id}
                onClick={() => setFilter(id)}
              >
                {label}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="wizard-toggle"
            aria-pressed={multi}
            onClick={() => setMulti(!multi)}
          >
            {t("agents.pick.multi")}
          </button>
          <input
            className="directory-search"
            aria-label={t("agents.catalogSearch")}
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t("agents.wizard.searchPlaceholder")}
          />
          <button
            className="wizard-toggle"
            type="button"
            disabled={disabled || !selection.models.length}
            onClick={() => onSelect(selection.models, false)}
          >
            {t("agents.pick.clear")}
          </button>
        </div>
        <div className="directory-header">
          <label>
            <input
              type="checkbox"
              aria-label={t("agents.pick.visible")}
              disabled={disabled || !visible.length}
              checked={count > 0 && count === visible.length}
              ref={(node) => {
                if (node)
                  node.indeterminate = count > 0 && count < visible.length;
              }}
              onChange={(e) =>
                onSelect(
                  visible.map((row) => row.model),
                  e.target.checked,
                )
              }
            />
            {t("agents.pick.name")}
          </label>
          <span>
            {t("agents.wizard.context")} / {t("agents.wizard.output")}
          </span>
          <span>{t("agents.pick.caps")}</span>
          <span>{t("agents.wizard.primary")}</span>
        </div>
        <ul className="agent-model-list" aria-label={t("agents.wizard.models")}>
          {visible.map(({ model, selected, protocol, caps }) => (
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
                  <code title={safe(model)}>{safe(model)}</code>
                </label>
                <small>
                  {protocol ? safe(protocol) : t("agents.pick.unknown")}
                </small>
              </div>
              <div className="directory-limits">
                {caps.context ?? unknown}{" "}
                <span>/ {caps.output ?? unknown}</span>
              </div>
              <ul className="agent-model__capabilities">
                {caps.input?.length ? (
                  caps.input.map((input) => <li key={input}>{safe(input)}</li>)
                ) : (
                  <li>
                    {t("agents.wizard.input")} {unknown}
                  </li>
                )}
                {(["reasoning", "tools"] as const).map((key) => (
                  <li key={key} data-enabled={caps[key]}>
                    {t(`agents.wizard.${key}`)}{" "}
                    {caps[key] === null ? unknown : caps[key] ? "✓" : "×"}
                  </li>
                ))}
              </ul>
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
            </li>
          ))}
        </ul>
        {!visible.length && (
          <button
            type="button"
            className="text-button directory-reset"
            onClick={() => {
              setSearch("");
              setFilter("all");
              setMulti(false);
            }}
          >
            {t("agents.pick.empty")}
          </button>
        )}
      </section>
      {!selection.models.length && (
        <p className="agent-model-picker__empty" role="note">
          {t("agents.wizard.pickModels")}
        </p>
      )}
    </div>
  );
}
