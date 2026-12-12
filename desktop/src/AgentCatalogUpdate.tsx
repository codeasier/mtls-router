import { useI18n } from "./i18n";
import type { CatalogProbeState } from "./useAgentWizardController";

interface AgentCatalogUpdateProps {
  probe: CatalogProbeState | null;
  /** Model ids the current selection covers; only those can adopt router values. */
  draftModelIds: string[];
  disabled: boolean;
  onProbe(): void;
  onRefresh(): void;
  onAdopt(modelId: string): void;
}

/**
 * Read-only catalog drift notice, rendered as one compact status bar. It never
 * blocks configuration: an unfetchable catalog or a missing baseline is
 * reported as such, and adopting a router value is an ordinary draft edit that
 * still needs preview and write.
 */
export function AgentCatalogUpdate({
  probe,
  draftModelIds,
  disabled,
  onProbe,
  onRefresh,
  onAdopt,
}: AgentCatalogUpdateProps) {
  const { t } = useI18n();
  if (!probe) return null;

  const update = probe.update;
  const baseline = update?.baseline ?? null;
  const drifted = update?.drifted ?? [];
  const missing = update?.missing ?? [];
  const added = update?.added ?? [];
  const checking = probe.status === "checking";
  const undeterminable =
    probe.status === "ok" &&
    (baseline === null ||
      baseline === "missing" ||
      baseline === "undeterminable");
  const unchanged =
    probe.status === "ok" &&
    baseline === "present" &&
    drifted.length === 0 &&
    missing.length === 0 &&
    added.length === 0;
  const changes = drifted.length + missing.length + added.length;

  const status =
    probe.status === "checking"
      ? t("agents.catalog.checking")
      : probe.status === "unconfirmed"
        ? t("agents.catalog.unconfirmed")
        : undeterminable
          ? t("agents.catalog.undeterminable")
          : unchanged
            ? t("agents.catalog.unchanged")
            : t("agents.catalog.changes", { count: changes });

  return (
    <section className="catalog-update" role="note">
      <div className="catalog-update__bar">
        <span className="catalog-update__title">
          {t("agents.catalog.title")}
        </span>
        <span className="catalog-update__status" data-state={probe.status}>
          {status}
        </span>
        <button
          type="button"
          className="text-button catalog-update__recheck"
          onClick={onProbe}
          disabled={disabled || checking}
        >
          {checking
            ? t("agents.catalog.checking")
            : t("agents.catalog.recheck")}
        </button>
      </div>

      {drifted.length > 0 && (
        <div className="catalog-update__group">
          <h4>{t("agents.catalog.drifted")}</h4>
          <ul>
            {drifted.map((entry) => (
              <li key={entry.id}>
                <code className="catalog-update__id">{entry.id}</code>
                <span className="catalog-update__fields">
                  {entry.fields.join(", ")}
                </span>
                {entry.fields.some(
                  (field) =>
                    field === "protocols" || field === "capability_score",
                ) && (
                  <button
                    type="button"
                    className="text-button"
                    disabled={disabled}
                    onClick={onRefresh}
                  >
                    {t("agents.claudeRank.refresh")}
                  </button>
                )}
                {draftModelIds.includes(entry.id) &&
                entry.fields.some(
                  (field) =>
                    field !== "protocols" && field !== "capability_score",
                ) ? (
                  <button
                    type="button"
                    className="text-button"
                    disabled={disabled}
                    onClick={() => onAdopt(entry.id)}
                  >
                    {t("agents.catalog.adopt")}
                  </button>
                ) : !draftModelIds.includes(entry.id) ? (
                  <span className="catalog-update__hint">
                    {t("agents.catalog.notInDraft")}
                  </span>
                ) : null}
              </li>
            ))}
          </ul>
          <p className="catalog-update__note">
            {t("agents.catalog.adoptNote")}
          </p>
        </div>
      )}

      {missing.length > 0 && (
        <div className="catalog-update__group">
          <h4>{t("agents.catalog.missing")}</h4>
          <ul>
            {missing.map((id) => (
              <li key={id}>
                <code className="catalog-update__id">{id}</code>
              </li>
            ))}
          </ul>
          <p className="catalog-update__note">
            {t("agents.catalog.missingNote")}
          </p>
        </div>
      )}

      {added.length > 0 && (
        <div className="catalog-update__group">
          <h4>{t("agents.catalog.added")}</h4>
          <ul>
            {added.map((id) => (
              <li key={id}>
                <code className="catalog-update__id">{id}</code>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
