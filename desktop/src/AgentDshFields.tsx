import {
  DSH_SUPPORTED_PROTOCOLS,
  DSH_SUPPORTED_MODALITIES,
  dshModelDraftError,
  emptyDshModelDraft,
  refreshDshModelDraft,
  selectableDshProfiles,
  type DshDraft,
  type DshModelDraft,
  type DshValidationError,
} from "./dshConfig";
import { useI18n } from "./i18n";
import type { TranslationKey } from "./locales/zh-CN";
import type {
  DshInputModality,
  DshProfileState,
  DshState,
  ModelDetails,
} from "./ipc";

interface AgentDshFieldsProps {
  draft: DshDraft;
  errors: DshValidationError[];
  state: DshState | undefined;
  models: string[];
  details: ModelDetails[] | undefined;
  disabled: boolean;
  onChange(draft: DshDraft): void;
}

function detailFor(
  details: ModelDetails[] | undefined,
  id: string,
): ModelDetails | undefined {
  return details?.find((detail) => detail.id === id);
}

/** Every failure must have a message; the compiler enforces the mapping. */
const ERROR_KEYS: Record<DshValidationError, TranslationKey> = {
  "profiles.required": "agents.dsh.error.profiles.required",
  "profiles.tooMany": "agents.dsh.error.profiles.tooMany",
  "profiles.duplicate": "agents.dsh.error.profiles.duplicate",
  "profiles.unknown": "agents.dsh.error.profiles.unknown",
  "profiles.invalid": "agents.dsh.error.profiles.invalid",
  "profiles.unwritable": "agents.dsh.error.profiles.unwritable",
  "routeKey.required": "agents.dsh.error.routeKey.required",
  "routeKey.invalid": "agents.dsh.error.routeKey.invalid",
  "routeKey.reserved": "agents.dsh.error.routeKey.reserved",
  "ref.required": "agents.dsh.error.ref.required",
  "ref.invalid": "agents.dsh.error.ref.invalid",
  "api.required": "agents.dsh.error.api.required",
  "api.unsupported": "agents.dsh.error.api.unsupported",
  "models.required": "agents.dsh.error.models.required",
  "models.tooMany": "agents.dsh.error.models.tooMany",
  "models.duplicateId": "agents.dsh.error.models.duplicateId",
  "models.invalidId": "agents.dsh.error.models.invalidId",
  "models.invalidName": "agents.dsh.error.models.invalidName",
  "models.contextWindow": "agents.dsh.error.models.contextWindow",
  "models.maxTokens": "agents.dsh.error.models.maxTokens",
  "models.input": "agents.dsh.error.models.input",
  "homePatch.override": "agents.dsh.error.homePatch.override",
};

export function AgentDshFields({
  draft,
  errors,
  state,
  models,
  details,
  disabled,
  onChange,
}: AgentDshFieldsProps) {
  const { t } = useI18n();
  const selectable = selectableDshProfiles(state);
  const unusable: DshProfileState[] = (state?.profiles ?? []).filter(
    (profile) => !selectable.includes(profile),
  );
  const chosen = new Set(draft.profiles);
  const availableModels = models.filter(
    (id) => !draft.models.some((model) => model.id === id),
  );

  function update(patch: Partial<DshDraft>) {
    onChange({ ...draft, ...patch });
  }

  function updateModel(id: string, patch: Partial<DshModelDraft>) {
    update({
      models: draft.models.map((model) =>
        model.id === id
          ? {
              ...model,
              ...patch,
              overridden: { ...model.overridden, ...patch.overridden },
            }
          : model,
      ),
    });
  }

  function toggleProfile(name: string, selected: boolean) {
    const next = selected
      ? [...draft.profiles, name]
      : draft.profiles.filter((profile) => profile !== name);
    update({ profiles: next });
  }

  function addModel(id: string) {
    if (!id) return;
    const draftModel = refreshDshModelDraft(
      emptyDshModelDraft(id),
      detailFor(details, id),
    );
    update({ models: [...draft.models, draftModel] });
  }

  function removeModel(id: string) {
    update({ models: draft.models.filter((model) => model.id !== id) });
  }

  return (
    <div className="agent-dsh-fields">
      {state?.home_patch_overrides && (
        <p className="drift-note" role="alert">
          {t("agents.dsh.homePatchOverride")}
        </p>
      )}
      <p className="source-note" role="note">
        {t("agents.dsh.scopeNote")}
      </p>
      <p className="source-note" role="note">
        {t("agents.dsh.overlayNote")}
      </p>

      <fieldset disabled={disabled}>
        <legend>{t("agents.dsh.profiles")}</legend>
        {selectable.length === 0 && (
          <p className="validation-path" role="alert">
            {t("agents.dsh.noProfiles")}
          </p>
        )}
        <ul className="agent-dsh-fields__profiles">
          {selectable.map((profile) => (
            <li key={profile.name}>
              <label>
                <input
                  type="checkbox"
                  checked={chosen.has(profile.name)}
                  onChange={(event) =>
                    toggleProfile(profile.name, event.target.checked)
                  }
                />
                <span>{profile.name}</span>
                <span className="agent-dsh-fields__hint">
                  {profile.configured
                    ? t("agents.dsh.profileConfigured")
                    : t("agents.dsh.profileEmpty")}
                </span>
              </label>
            </li>
          ))}
          {unusable.map((profile) => (
            <li key={profile.name}>
              <label>
                <input type="checkbox" checked={false} disabled readOnly />
                <span>{profile.name}</span>
                <span className="agent-dsh-fields__hint">
                  {profile.invalid
                    ? t("agents.dsh.profileInvalid")
                    : t("agents.dsh.profileReadonly")}
                </span>
              </label>
            </li>
          ))}
        </ul>
      </fieldset>

      <label className="agent-dsh-fields__field">
        <span>{t("agents.dsh.routeKey")}</span>
        <input
          type="text"
          value={draft.route_key}
          aria-invalid={errors.some((error) => error.startsWith("routeKey."))}
          onChange={(event) => update({ route_key: event.target.value })}
        />
      </label>

      <label className="agent-dsh-fields__field">
        <span>{t("agents.dsh.ref")}</span>
        <input
          type="text"
          value={draft.api_key_env}
          aria-invalid={errors.some((error) => error.startsWith("ref."))}
          onChange={(event) => update({ api_key_env: event.target.value })}
        />
      </label>

      <label className="agent-dsh-fields__field">
        <span>{t("agents.dsh.protocol")}</span>
        <select
          value={draft.api}
          aria-invalid={errors.some((error) => error.startsWith("api."))}
          onChange={(event) => update({ api: event.target.value })}
        >
          <option value="">{t("agents.dsh.protocolPlaceholder")}</option>
          {DSH_SUPPORTED_PROTOCOLS.map((protocol) => (
            <option key={protocol} value={protocol}>
              {protocol}
            </option>
          ))}
        </select>
      </label>
      <p className="agent-dsh-fields__hint">{t("agents.dsh.protocolNote")}</p>

      <fieldset disabled={disabled}>
        <legend>{t("agents.dsh.models")}</legend>
        {draft.models.length === 0 && (
          <p className="validation-path" role="alert">
            {t("agents.dsh.noModels")}
          </p>
        )}
        <ul className="agent-dsh-fields__models">
          {draft.models.map((model) => {
            const modelError = dshModelDraftError(model);
            const detail = detailFor(details, model.id);
            const derived = refreshDshModelDraft(
              emptyDshModelDraft(model.id),
              detail,
            );
            const stale =
              !model.overridden.context_window &&
              model.context_window !== derived.context_window;
            return (
              <li key={model.id}>
                <p className="agent-dsh-fields__model-id">{model.id}</p>
                <label className="agent-dsh-fields__field">
                  <span>{t("agents.dsh.modelName")}</span>
                  <input
                    type="text"
                    value={model.name}
                    onChange={(event) =>
                      updateModel(model.id, {
                        name: event.target.value,
                        overridden: { ...model.overridden, name: true },
                      })
                    }
                  />
                </label>
                <label className="agent-dsh-fields__field">
                  <span>
                    {t("agents.dsh.contextWindow")}
                    {model.overridden.context_window
                      ? ` (${t("agents.dsh.overridden")})`
                      : detail
                        ? ` (${t("agents.dsh.derived")})`
                        : ` (${t("agents.dsh.unknown")})`}
                  </span>
                  <input
                    type="text"
                    inputMode="numeric"
                    value={model.context_window}
                    aria-invalid={modelError.context_window}
                    onChange={(event) =>
                      updateModel(model.id, {
                        context_window: event.target.value,
                        overridden: {
                          ...model.overridden,
                          context_window: true,
                        },
                      })
                    }
                  />
                </label>
                {stale && (
                  <p className="agent-dsh-fields__hint" role="note">
                    {t("agents.dsh.derivedChanged")}
                  </p>
                )}
                <label className="agent-dsh-fields__field">
                  <span>
                    {t("agents.dsh.maxTokens")}
                    {model.overridden.max_tokens
                      ? ` (${t("agents.dsh.overridden")})`
                      : detail
                        ? ` (${t("agents.dsh.derived")})`
                        : ` (${t("agents.dsh.unknown")})`}
                  </span>
                  <input
                    type="text"
                    inputMode="numeric"
                    value={model.max_tokens}
                    aria-invalid={modelError.max_tokens}
                    onChange={(event) =>
                      updateModel(model.id, {
                        max_tokens: event.target.value,
                        overridden: {
                          ...model.overridden,
                          max_tokens: true,
                        },
                      })
                    }
                  />
                </label>
                <fieldset className="agent-dsh-fields__modalities">
                  <legend>
                    {t("agents.dsh.input")}
                    {model.overridden.input
                      ? ` (${t("agents.dsh.overridden")})`
                      : ` (${t("agents.dsh.derived")})`}
                  </legend>
                  {DSH_SUPPORTED_MODALITIES.map((modality) => (
                    <label key={modality}>
                      <input
                        type="checkbox"
                        checked={model.input.includes(
                          modality as DshInputModality,
                        )}
                        onChange={(event) => {
                          const next = event.target.checked
                            ? [...model.input, modality as DshInputModality]
                            : model.input.filter((value) => value !== modality);
                          updateModel(model.id, {
                            input: next,
                            overridden: { ...model.overridden, input: true },
                          });
                        }}
                      />
                      <span>{modality}</span>
                    </label>
                  ))}
                </fieldset>
                <button
                  type="button"
                  className="text-button"
                  onClick={() => removeModel(model.id)}
                >
                  {t("agents.dsh.removeModel")}
                </button>
              </li>
            );
          })}
        </ul>
        <label className="agent-dsh-fields__field">
          <span>{t("agents.dsh.addModel")}</span>
          <select
            value=""
            disabled={availableModels.length === 0}
            onChange={(event) => addModel(event.target.value)}
          >
            <option value="">{t("agents.dsh.addModelPlaceholder")}</option>
            {availableModels.map((id) => (
              <option key={id} value={id}>
                {id}
              </option>
            ))}
          </select>
        </label>
      </fieldset>

      {errors.length > 0 && (
        <ul className="validation-path" role="alert">
          {errors.map((error) => (
            <li key={error}>{t(ERROR_KEYS[error])}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
