import { useI18n } from "./i18n";
import type { CatalogProbeState } from "./useAgentWizardController";

interface AgentCatalogUpdateProps {
  probe: CatalogProbeState | null;
  /** Model ids the current draft writes; only those can adopt router values. */
  draftModelIds: string[];
  disabled: boolean;
  onProbe(): void;
  onAdopt(modelId: string): void;
}

/**
 * Read-only catalog drift notice. It never blocks configuration: an
 * unfetchable catalog or a missing baseline is reported as such, and adopting a
 * router value is an ordinary draft edit that still needs preview and write.
 */
export function AgentCatalogUpdate({
  probe,
  draftModelIds,
  disabled,
  onProbe,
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

  return (
    <section
      className="catalog-update"
      aria-labelledby="catalog-update-heading"
      role="note"
    >
      <div className="catalog-update__header">
        <h3 id="catalog-update-heading">{t("agents.catalog.title")}</h3>
        <button
          type="button"
          className="text-button"
          onClick={onProbe}
          disabled={disabled || checking}
        >
          {checking
            ? t("agents.catalog.checking")
            : t("agents.catalog.recheck")}
        </button>
      </div>

      {checking && <p role="status">{t("agents.catalog.checking")}</p>}
      {probe.status === "unconfirmed" && (
        <p className="catalog-update__note">
          {t("agents.catalog.unconfirmed")}
        </p>
      )}
      {undeterminable && (
        <p className="catalog-update__note">
          {t("agents.catalog.undeterminable")}
        </p>
      )}
      {unchanged && (
        <p className="catalog-update__note">{t("agents.catalog.unchanged")}</p>
      )}

      {drifted.length > 0 && (
        <div className="catalog-update__group">
          <h4>{t("agents.catalog.drifted")}</h4>
          <ul>
            {drifted.map((entry) => (
              <li key={entry.id}>
                <span className="catalog-update__id">{entry.id}</span>
                <span className="catalog-update__fields">
                  {entry.fields.join(", ")}
                </span>
                {draftModelIds.includes(entry.id) ? (
                  <button
                    type="button"
                    className="text-button"
                    disabled={disabled}
                    onClick={() => onAdopt(entry.id)}
                  >
                    {t("agents.catalog.adopt")}
                  </button>
                ) : (
                  <span className="catalog-update__hint">
                    {t("agents.catalog.notInDraft")}
                  </span>
                )}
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
                <span className="catalog-update__id">{id}</span>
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
                <span className="catalog-update__id">{id}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
