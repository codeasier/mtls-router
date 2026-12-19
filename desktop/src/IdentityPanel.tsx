import { useCallback, useEffect, useRef, useState } from "react";
import { useI18n } from "./i18n";
import type { DesktopApi, IdentityAuthorization, IdentitySummary } from "./ipc";
import type { TranslationKey } from "./locales/zh-CN";

const phases = new Set([
  "logged_out",
  "login_pending",
  "authenticated",
  "refreshing",
  "login_expired",
  "needs_login",
  "logout_pending",
  "membership_required",
  "unavailable",
]);

const errorMessages: Record<string, TranslationKey> = {
  AUTH_UNAVAILABLE: "identity.error.serviceUnavailable",
  ROUTER_LOGIN_REQUIRED: "identity.error.loginRequired",
  ROUTER_SESSION_EXPIRED: "identity.error.loginRequired",
  AUTH_CLOCK_SKEW: "identity.error.clockSkew",
  AUTH_LOGIN_EXPIRED: "identity.error.loginExpired",
  AUTH_LOGIN_DENIED: "identity.error.loginDenied",
  AUTH_LOGIN_CANCELLED: "identity.error.loginCancelled",
  ORG_MEMBERSHIP_REQUIRED: "identity.phase.membership_required",
  AUTH_OPERATION_CONFLICT: "identity.error.operationConflict",
  AUTH_STORAGE_UNAVAILABLE: "identity.error.storageUnavailable",
  AUTH_BUSY: "identity.error.busy",
  AUTH_SLOW_DOWN: "identity.error.busy",
  AUTH_STATE_INVALID: "identity.error.invalidState",
  CERT_SERVICE_UNAVAILABLE: "identity.error.certServiceUnavailable",
  IDENTITY_NETWORK_UNAVAILABLE: "identity.error.networkUnavailable",
  CERT_REAUTH_REQUIRED: "identity.error.certReauthRequired",
  CERT_OPERATION_CONFLICT: "identity.error.operationConflict",
  IDENTITY_STORAGE_UNAVAILABLE: "identity.error.storageUnavailable",
  IDENTITY_BUSY: "identity.error.busy",
  IDENTITY_STATE_INVALID: "identity.error.invalidState",
};

function errorCode(error: unknown): string | null {
  return typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string"
    ? error.code
    : null;
}

function AuthorizationCode({ code }: { code: string }) {
  const { t } = useI18n();
  const [status, setStatus] = useState<"idle" | "copied" | "failed">("idle");
  useEffect(() => {
    if (status === "idle") return;
    const timer = window.setTimeout(() => setStatus("idle"), 3000);
    return () => window.clearTimeout(timer);
  }, [status]);
  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setStatus("copied");
    } catch {
      setStatus("failed");
    }
  }
  return (
    <>
      <div className="identity-panel__code-row">
        <strong className="identity-panel__short-code">{code}</strong>
        <button
          type="button"
          className="text-button"
          onClick={() => void copy()}
        >
          {t(status === "copied" ? "identity.copied" : "identity.copy")}
        </button>
      </div>
      {status === "failed" && <p role="alert">{t("identity.copyFailed")}</p>}
    </>
  );
}

export function IdentityPanel({
  api,
  maintenance = false,
  inline = false,
  onMaintenance,
  confirmationPending = false,
}: {
  api: DesktopApi;
  maintenance?: boolean;
  inline?: boolean;
  onMaintenance?: () => void;
  confirmationPending?: boolean;
}) {
  const { t } = useI18n();
  const [summary, setSummary] = useState<IdentitySummary | null>(null);
  const [authorization, setAuthorization] =
    useState<IdentityAuthorization | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [operationError, setOperationError] = useState<string | null>(null);
  const epoch = useRef({ value: 0 });
  const working = useRef(false);
  const refresh = useCallback(async () => {
    if (!api.getIdentityStatus || working.current) return;
    const current = ++epoch.current.value;
    try {
      const next = await api.getIdentityStatus();
      if (current !== epoch.current.value) return;
      setSummary(next);
      setFailed(Boolean(next.last_error));
      setAuthorization((current) =>
        current?.verification_uri === next.verification_uri ? current : null,
      );
    } catch (error) {
      if (current === epoch.current.value) {
        setFailed(true);
        setOperationError(errorCode(error));
      }
    }
  }, [api]);
  useEffect(() => {
    const guard = epoch.current;
    void Promise.resolve().then(refresh);
    const timer = window.setInterval(() => void refresh(), 5000);
    return () => {
      window.clearInterval(timer);
      guard.value++;
    };
  }, [refresh]);
  async function act(operation: "connect" | "renew" | "disconnect") {
    if (working.current) return;
    working.current = true;
    const current = ++epoch.current.value;
    setBusy(true);
    setFailed(false);
    setOperationError(null);
    try {
      if (operation === "connect") {
        const next = await api.connectIdentity?.();
        if (current === epoch.current.value && next) setAuthorization(next);
      } else if (operation === "renew") {
        await api.renewIdentity?.();
      } else {
        await api.disconnectIdentity?.();
        if (current === epoch.current.value) setAuthorization(null);
      }
    } catch (error) {
      if (current === epoch.current.value) {
        setFailed(true);
        setOperationError(errorCode(error));
      }
    } finally {
      working.current = false;
      if (current === epoch.current.value) {
        setBusy(false);
        void refresh();
      }
    }
  }
  if (!api.getIdentityStatus || confirmationPending) return null;
  const phase =
    summary && phases.has(summary.phase) ? summary.phase : "logged_out";
  const active = phase === "authenticated" || phase === "refreshing";
  const quiet = maintenance || inline;
  if (active && !failed && !summary?.last_error && !quiet) return null;
  const code = operationError ?? summary?.last_error;
  const errorText = (code && errorMessages[code]) || "identity.failed";
  const pending =
    authorization ??
    (summary?.verification_uri && summary.short_code
      ? {
          verification_uri: summary.verification_uri,
          short_code: summary.short_code,
          browser_opened: true,
        }
      : null);
  return (
    <div
      className={
        inline
          ? "identity-inline"
          : maintenance
            ? "identity-maintenance"
            : "dialog-backdrop identity-backdrop"
      }
    >
      <section
        className={
          inline ? "identity-panel identity-panel--inline" : "identity-panel"
        }
        role={quiet ? "region" : "dialog"}
        aria-modal={quiet ? undefined : true}
        aria-label={t("identity.title")}
        aria-busy={busy}
      >
        <header className="identity-panel__header">
          <div className="identity-panel__brand">
            <span className="brand-mark" aria-hidden="true">
              CR
            </span>
            <div>
              <p className="overline">CodeasierRouter</p>
              <h2>{t("identity.title")}</h2>
            </div>
          </div>
          <span className="signal">
            {t(`identity.phase.${phase}` as TranslationKey)}
          </span>
        </header>
        <div className="identity-panel__copy">
          <p>{t("identity.keyIndependent")}</p>
          {summary?.account && (
            <p>{t("identity.account", { user: summary.account.username })}</p>
          )}
          {summary?.remote_revocation_pending && (
            <small role="status">{t("identity.remotePending")}</small>
          )}
          {pending && (
            <div className="identity-panel__code" role="status">
              <p>{t("identity.confirm")}</p>
              <AuthorizationCode
                key={pending.verification_uri}
                code={pending.short_code}
              />
              <code>{pending.verification_uri}</code>
              {!pending.browser_opened && (
                <p>{t("identity.browserNotOpened")}</p>
              )}
            </div>
          )}
          {(failed || code) && (
            <p className="identity-panel__error" role="alert">
              {t(errorText)}
            </p>
          )}
        </div>
        <div className="action-row identity-panel__actions">
          {!active && (
            <button
              type="button"
              className="control-button"
              disabled={busy}
              onClick={() => void act("connect")}
            >
              {t("identity.connect")}
            </button>
          )}
          {(pending ||
            summary?.account ||
            active ||
            phase === "needs_login" ||
            phase === "membership_required" ||
            phase === "login_expired") && (
            <button
              type="button"
              className="text-button"
              disabled={busy}
              onClick={() => void act("disconnect")}
            >
              {t(pending ? "identity.cancel" : "identity.disconnect")}
            </button>
          )}
          <button
            type="button"
            className="text-button"
            disabled={busy}
            onClick={() => void act("renew")}
          >
            {t("identity.renew")}
          </button>
          {!quiet && onMaintenance && (
            <button
              type="button"
              className="text-button"
              onClick={onMaintenance}
            >
              {t("identity.maintenance")}
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
