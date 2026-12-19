import type { TranslationKey } from "./zh-CN";

export const en: Record<TranslationKey, string> = {
  "identity.title": "GitCode authentication",
  "identity.phase.logged_out": "Sign-in required",
  "identity.phase.login_pending": "Waiting for browser authorization",
  "identity.phase.authenticated": "Authenticated",
  "identity.phase.refreshing": "Refreshing automatically",
  "identity.phase.login_expired": "Login expired; sign in again",
  "identity.phase.needs_login": "Sign-in required",
  "identity.phase.membership_required":
    "This account is not a member of the required organization",
  "identity.phase.unavailable":
    "Authentication temporarily unavailable; retry later",
  "identity.phase.logout_pending": "Signed out locally",
  "identity.keyIndependent":
    "Sign in with your GitCode account to continue using the console. Model calls keep your existing API key and Agent configuration.",
  "identity.account": "Account ID: {user}",
  "identity.expires": "Valid until: {date}",
  "identity.remotePending":
    "Remote sign-out is not yet confirmed. Late results cannot re-enable the disabled local session.",
  "identity.confirm":
    "Enter this code in your browser to sign in with GitCode.",
  "identity.copy": "Copy code",
  "identity.copied": "Copied",
  "identity.copyFailed": "Copy failed. Select the code and copy it manually.",
  "identity.failed":
    "Authentication could not be completed. Retry or sign in again.",
  "identity.error.serviceUnavailable":
    "The authentication service is unavailable. Check your network or retry later (AUTH_UNAVAILABLE).",
  "identity.error.clockSkew":
    "Check your system clock, synchronize it, then sign in again (AUTH_CLOCK_SKEW).",
  "identity.error.loginRequired":
    "The session is no longer valid. Sign in again.",
  "identity.error.loginExpired": "This login expired. Start a new sign-in.",
  "identity.error.loginDenied":
    "Sign-in was denied in the browser. You can start again.",
  "identity.error.loginCancelled": "This sign-in was cancelled.",
  "identity.error.certServiceUnavailable":
    "The authentication service is temporarily unavailable. This is a server problem; retry later (CERT_SERVICE_UNAVAILABLE).",
  "identity.error.networkUnavailable":
    "The authentication service could not be reached. Check your network and retry (IDENTITY_NETWORK_UNAVAILABLE).",
  "identity.error.membershipRequired":
    "This GitCode account is not a member of the required GitCode organization, so authentication cannot finish (ORG_MEMBERSHIP_REQUIRED).",
  "identity.error.certReauthRequired":
    "GitCode authorization is missing the required scope or has expired. Authorize again and allow all_user and read_groups (CERT_REAUTH_REQUIRED).",
  "identity.error.operationConflict":
    "Another authentication operation is still pending. Retry later (AUTH_OPERATION_CONFLICT).",
  "identity.error.storageUnavailable":
    "The local session store is unreadable (AUTH_STORAGE_UNAVAILABLE).",
  "identity.error.busy":
    "Authentication is busy or polling too quickly. Retry later.",
  "identity.error.invalidState":
    "The local session state is invalid and is not being used. Export diagnostics and follow the recovery guide (AUTH_STATE_INVALID).",
  "identity.connect": "Connect GitCode account",
  "identity.renew": "Refresh session",
  "identity.disconnect": "Sign out of GitCode",
  "identity.cancel": "Cancel sign-in",
  "identity.maintenance": "Updates and diagnostics",
  "identity.browserNotOpened":
    "The browser could not be opened. Copy the link above into a browser to sign in.",
  "app.homeAria": "CodeasierRouter home",
  "app.navigationAria": "Main navigation",
  "app.localMode": "Local mode",
  "app.safeControlPlane": "Safe control plane",
  "app.controlDesk": "CONTROL DESK",
  "app.sidebarCollapse": "Collapse sidebar",
  "app.sidebarExpand": "Expand sidebar",
  "app.sidebarExpandShort": "Expand",
  "app.updateBadgeAria": "A new version is available",
  "nav.router": "Router control",
  "nav.routerShort": "Router",
  "nav.agents": "Agent configuration",
  "nav.agentsShort": "Agent",
  "nav.apiKeys": "API key",
  "nav.apiKeysShort": "Key",
  "nav.usage": "Usage",
  "nav.usageShort": "Usage",
  "nav.images": "Chat images",
  "nav.imagesShort": "Images",
  "nav.logs": "Runtime logs",
  "nav.logsShort": "Logs",
  "nav.settings": "Settings",
  "nav.settingsShort": "Settings",
  "section.router.title": "Router control",
  "section.agents.title": "Agent configuration",
  "section.apiKeys.title": "API key",
  "section.usage.title": "Usage",
  "section.images.title": "Chat images",
  "section.logs.title": "Runtime logs",
  "section.settings.title": "Settings",
  "placeholder.overline": "STABLE MODULE BOUNDARY",
  "placeholder.heading": "Module not connected",
  "placeholder.description":
    "This area preserves stable navigation without performing reads, writes, or process operations.",
  "placeholder.waiting": "Pending a later task",
  "placeholder.claude": "Claude Code",
  "placeholder.opencode": "OpenCode",
  "placeholder.codex": "Codex",
  "router.state.notStarted.title": "Router is stopped",
  "router.state.notStarted.signal": "Stopped",
  "router.state.notStarted.detail":
    "The local listener is unavailable. Agent requests can be forwarded after startup.",
  "router.state.starting.title": "Starting router",
  "router.state.starting.signal": "Starting",
  "router.state.starting.detail":
    "Validating components and waiting for the local listener and upstream probe.",
  "router.state.healthy.title": "Router is healthy",
  "router.state.healthy.signal": "Running",
  "router.state.healthy.detail":
    "The local process is available and the upstream mTLS health check passed.",
  "router.state.degraded.title": "Upstream unavailable",
  "router.state.degraded.signal": "Degraded",
  "router.state.degraded.detail":
    "The router is still running, but the upstream health check failed.",
  "router.state.auth.login.title": "GitCode sign-in is required",
  "router.state.auth.login.signal": "Not authenticated",
  "router.state.auth.login.detail":
    "The router is still running, but there is no usable GitCode session, so model requests are rejected. This is not an upstream outage; complete sign-in in Settings.",
  "router.state.auth.membership.title": "This account is not admitted",
  "router.state.auth.membership.signal": "Access denied",
  "router.state.auth.membership.detail":
    "The router is still running, but the current GitCode account is not a member of the admitted organization, so model requests are rejected. Sign in with another account.",
  "router.state.auth.unavailable.title": "GitCode sign-in state is unavailable",
  "router.state.auth.unavailable.signal": "Auth unavailable",
  "router.state.auth.unavailable.detail":
    "The router is still running, but the authentication state cannot be confirmed right now (the auth service is unavailable or a session refresh is in progress), so model requests are rejected. Retry the health check later.",
  "router.state.stale.title": "Health check is out of date",
  "router.state.stale.signal": "Out of date",
  "router.state.stale.detail":
    "The router is still running. Wait for the next automatic sync, or retry the health check. This result is not a current healthy status.",
  "router.state.pending.title": "Health check has no result yet",
  "router.state.pending.signal": "Awaiting check",
  "router.state.pending.detail":
    "The router is still running. The upstream health check has not returned a current result yet.",
  "router.state.external.title": "External router is running",
  "router.state.external.signal": "Externally managed",
  "router.state.external.detail":
    "A compatible external router was identified. The desktop application will not stop it.",
  "router.state.occupied.title": "Port is occupied",
  "router.state.occupied.signal": "Port conflict",
  "router.state.occupied.detail":
    "An unknown process owns the local port. Force termination requires either complete identity verification or an explicitly warned Windows PID-only confirmation.",
  "router.state.failed.title": "Router failed to start",
  "router.state.failed.signal": "Action required",
  "router.state.failed.detail":
    "A startup problem was identified. Follow the guidance below and retry; technical details remain available.",
  "router.state.unavailable.title": "Router status unavailable",
  "router.state.unavailable.signal": "Status unavailable",
  "router.state.unavailable.detail":
    "The desktop could not read the router status. It will retry automatically.",
  "router.state.reinstall.title": "Desktop components are invalid",
  "router.state.reinstall.signal": "Reinstall required",
  "router.state.reinstall.detail":
    "A packaged router component is missing or does not match this desktop build. Reinstall the desktop application from a trusted package.",
  "router.state.stopping.title": "Stopping router",
  "router.state.stopping.signal": "Stopping",
  "router.state.stopping.detail":
    "Verifying process identity and performing a safe shutdown.",
  "router.state.legacy.title": "A historical desktop router is running",
  "router.state.legacy.signal": "Migration required",
  "router.state.legacy.detail":
    "This installation is correlated with a still-running older desktop router. Start will reclaim or stop and recreate it using complete process identity, never PID-only termination.",
  "router.health.unavailable": "Unavailable",
  "router.health.unknown": "Awaiting check",
  "router.health.checking": "Checking",
  "router.health.healthy": "Healthy",
  "router.health.degraded": "Upstream unavailable",
  "router.health.auth.login": "Not authenticated",
  "router.health.auth.membership": "Access denied",
  "router.health.auth.unavailable": "Auth unavailable",
  "router.authAction": "Open Settings to sign in",
  "router.health.stale": "Result expired",
  "router.lastChecked.label": "Last checked",
  "router.lastChecked.never": "Not checked yet",
  "router.error.load":
    "Unable to read router status ({code}). Copy the diagnostic snapshot or export the log bundle for the maintainer before considering a restart.",
  "router.error.start":
    "Startup failed. Review the safely filtered logs and retry.",
  "router.error.stop":
    "Stop failed. No signal was sent to an unverified process.",
  "router.error.health":
    "Health check failed. Router process state was not affected.",
  "router.error.sidecarReinstall":
    "A required packaged component is missing or invalid. Reinstall the desktop application; no component will be downloaded automatically.",
  "router.copySnapshot": "Copy diagnostic snapshot",
  "router.exportBundle": "Export log bundle",
  "router.exportHint":
    "The bundle includes raw local runtime logs. Send it only to the maintainer, not to a public group.",
  "router.snapshotCopied": "Diagnostic snapshot copied.",
  "router.snapshotCopyFailed": "Unable to copy the diagnostic snapshot.",
  "router.exportCancelled": "Export cancelled.",
  "router.exportFailed": "Unable to export the log bundle.",
  "router.failureGuide.overline": "PROBLEM IDENTIFIED",
  "router.failureGuide.nextStep": "Recommended action",
  "router.failureGuide.upstream.title":
    "Cannot connect to the upstream service",
  "router.failureGuide.upstream.detail":
    "The pre-start mTLS connection check failed, so the router did not open its local address and will not accept Agent requests.",
  "router.failureGuide.upstream.action":
    "Confirm that the network, VPN, or proxy is available and retry. If it persists, ask the service administrator to verify the upstream and client credentials.",
  "router.failureGuide.credentials.title": "Router credentials cannot be used",
  "router.failureGuide.credentials.detail":
    "The packaged client certificate, private key, or trust chain cannot establish an mTLS connection.",
  "router.failureGuide.credentials.action":
    "Install the latest trusted package from the service administrator and retry. Do not replace individual credential files manually.",
  "router.failureGuide.configuration.title":
    "Router startup configuration is invalid",
  "router.failureGuide.configuration.detail":
    "The local listener, upstream address, or connection probe configuration does not meet startup requirements.",
  "router.failureGuide.configuration.action":
    "Restart the desktop application. If it happens again, reinstall the latest trusted package.",
  "router.failureGuide.log-storage.title": "Cannot prepare runtime logs",
  "router.failureGuide.log-storage.detail":
    "The router cannot create or open its local log location, so startup stopped rather than running without diagnostics.",
  "router.failureGuide.log-storage.action":
    "Check disk space and write access to the application data directory, close programs that may lock the log, and retry.",
  "router.failureGuide.local-port.title": "Cannot open the local port",
  "router.failureGuide.local-port.detail":
    "The router could not listen on its local address, so Agent requests cannot reach it.",
  "router.failureGuide.local-port.action":
    "Confirm that {listen} is not used by another program and retry. Restart the desktop application if needed.",
  "router.failureGuide.local-port-reserved.title":
    "Local port is reserved by Windows",
  "router.failureGuide.local-port-reserved.detail":
    "Windows refused to listen on {listen}. This usually means WSL or Hyper-V reserved the port, not that another program is using it. There is no occupant to terminate.",
  "router.failureGuide.local-port-reserved.action":
    "In Administrator PowerShell, run netsh interface ipv4 show excludedportrange protocol=tcp. If this port is inside a reserved range, run wsl --shutdown or restart Windows, then retry. If the range cannot be cleared, enter another 127.0.0.1 port below. That override becomes this installation's only listener. Do not force-terminate a process that is not there.",
  "router.listenOverride.overline": "Loopback override",
  "router.listenOverride.heading": "Use another local port",
  "router.listenOverride.detail":
    "This installation will listen only on 127.0.0.1 and the port you enter. The next start will not try 19099 first. Existing Claude, opencode, or Codex files that still point at the old URL need a new preview and write; the router is not Agent-ready until that rewrite succeeds.",
  "router.listenOverride.portLabel": "Port",
  "router.listenOverride.hostPrefix": "127.0.0.1",
  "router.listenOverride.apply": "Use this port and restart",
  "router.listenOverride.reset": "Reset to 127.0.0.1:19099",
  "router.listenOverride.resetHint":
    "This installation currently listens on {listen} instead of the factory default 127.0.0.1:19099. Reset restarts immediately, discards an unsaved Agent draft, and leaves existing Agent files on the override URL until you preview and write again.",
  "router.listenOverride.invalidConfig":
    "This installation's listen override file is corrupt or incompatible, so the router cannot start. Reset deletes listen-override.json and restarts. You can also delete that file in the data directory shown in Settings, then reopen the app.",
  "router.listenOverride.invalidPort":
    "Enter a port from 1 to 65535. 0, LAN addresses, localhost, and [::1] are not accepted.",
  "router.listenOverride.unavailable":
    "A listen override is only available after a reserved-port listen failure with no occupant.",
  "router.listenOverride.failed": "Unable to save the listen override.",
  "router.listenOverride.restarting":
    "Saved. Restarting the desktop application…",
  "router.listenOverride.restartBlocked":
    "Restart is blocked, so the listen override was not saved. Try again when no other Router action is in progress.",
  "router.failureGuide.process-launch.title":
    "The system could not start the router component",
  "router.failureGuide.process-launch.detail":
    "The desktop application validated the component, but the operating system did not create the router process.",
  "router.failureGuide.process-launch.action":
    "Restart the desktop application and retry. If it persists, check security software or reinstall the trusted package.",
  "router.failureGuide.process-identity.title":
    "Cannot safely identify the router process",
  "router.failureGuide.process-identity.detail":
    "A router process was created, but the desktop application could not verify its complete identity and did not take ownership.",
  "router.failureGuide.process-identity.action":
    "Restart the desktop application and retry. If it repeats, reinstall the latest trusted package.",
  "router.failureGuide.readiness.title": "Router startup timed out",
  "router.failureGuide.readiness.detail":
    "The router process did not provide verifiable local status within the startup deadline.",
  "router.failureGuide.readiness.action":
    "Check the technical details for a connection error, verify the network, and retry. Contact the service administrator if timeouts continue.",
  "router.failureGuide.component-identity.title":
    "Router component identity does not match",
  "router.failureGuide.component-identity.detail":
    "The running process reported a version or deployment identity that differs from this desktop build, so ownership was refused.",
  "router.failureGuide.component-identity.action":
    "Exit other CodeasierRouter instances and reinstall the desktop application from one trusted package.",
  "router.failureGuide.state-reconcile.title":
    "Cannot confirm the existing router state",
  "router.failureGuide.state-reconcile.detail":
    "The desktop application could not safely verify or clear an existing state record, so it did not start another router.",
  "router.failureGuide.state-reconcile.action":
    "Exit other desktop instances and stop separately managed routers before retrying. Do not manually delete state files that may still be in use.",
  "router.failureGuide.state-storage.title": "Cannot save router runtime state",
  "router.failureGuide.state-storage.detail":
    "The router process started, but ownership state could not be stored safely, so startup was cancelled.",
  "router.failureGuide.state-storage.action":
    "Check disk space and write access to the application data directory, then restart the desktop application and retry.",
  "router.failureGuide.shutdown.title": "Router did not shut down cleanly",
  "router.failureGuide.shutdown.detail":
    "The router encountered an error while stopping service and has been marked unavailable.",
  "router.failureGuide.shutdown.action":
    "Restart the desktop application and review runtime logs. If it repeats, provide the technical details to the service administrator.",
  "router.failureGuide.unexpected-exit.title":
    "The running router exited unexpectedly",
  "router.failureGuide.unexpected-exit.detail":
    "A previously available router process ended, and the local address no longer accepts Agent requests.",
  "router.failureGuide.unexpected-exit.action":
    "Review runtime logs and retry startup. If it exits again, provide the technical details to the service administrator.",
  "router.failureGuide.process-exit.title": "Router exited during startup",
  "router.failureGuide.process-exit.detail":
    "The component was executed but ended before local listening and identity verification completed.",
  "router.failureGuide.process-exit.action":
    "Resolve the specific cause shown in the technical details and retry. If no cause is available, restart the desktop application.",
  "router.failureGuide.sidecar-resolution.title":
    "The management component could not be validated",
  "router.failureGuide.sidecar-resolution.detail":
    "The desktop could not validate its embedded manager identity or installation metadata, so the control plane did not start.",
  "router.failureGuide.sidecar-resolution.action":
    "Reinstall the desktop application from a trusted package; no component is downloaded or replaced separately.",
  "router.failureGuide.spawn.title": "The management component could not start",
  "router.failureGuide.spawn.detail":
    "The operating system did not create the manager process, so the desktop cannot manage the router.",
  "router.failureGuide.spawn.action":
    "Restart the desktop application. If this persists, check security software and reinstall from a trusted package.",
  "router.failureGuide.handshake.title": "Manager handshake failed",
  "router.failureGuide.handshake.detail":
    "The manager started, but its version, deployment, or protocol identity does not match this desktop build.",
  "router.failureGuide.handshake.action":
    "Quit other instances and reinstall the desktop application from the same trusted package.",
  "router.failureGuide.protocol-parse.title":
    "The manager protocol response could not be parsed",
  "router.failureGuide.protocol-parse.detail":
    "The manager returned output that does not match the protocol, so the desktop discarded it.",
  "router.failureGuide.protocol-parse.action":
    "Restart the desktop application. If it repeats, provide the technical details to the service administrator.",
  "router.failureGuide.watchdog-timeout.title": "The manager timed out",
  "router.failureGuide.watchdog-timeout.detail":
    "The manager did not return within the protocol deadline. Requests with uncertain delivery were not replayed.",
  "router.failureGuide.watchdog-timeout.action":
    "Restart the desktop application and retry. Do not resubmit an in-flight write or terminate operation.",
  "router.failureGuide.internal.title": "Router startup did not complete",
  "router.failureGuide.internal.detail":
    "The desktop application did not receive enough information to classify the failure safely, so the router remains stopped.",
  "router.failureGuide.internal.action":
    "Review runtime logs and retry. If the problem persists, provide the technical details to the service administrator.",
  "router.failureDiagnostics": "Router failure diagnostics",
  "router.failureTechnicalDetails": "Technical details",
  "router.failureTechnicalHint": "Raw error codes and safely filtered logs",
  "router.failureLastError": "Last error",
  "router.failureRecentLogs": "Recent safely filtered logs",
  "router.viewFullRuntimeLogs": "View runtime logs",
  "router.panelOverline": "PROCESS / UPSTREAM",
  "router.instrumentNote":
    "Process availability and upstream health are monitored independently",
  "router.processStatus": "Process status",
  "router.processStatusLastKnown": "Process status (last known)",
  "router.upstreamHealth": "Upstream health",
  "router.upstreamHealthLastKnown": "Upstream health (last known)",
  "router.localAddress": "Local address",
  "router.actionsAria": "Router actions",
  "router.diagnostics": "Diagnostics and export",
  "router.start": "Start router",
  "router.stop": "Stop router",
  "router.retryHealth": "Retry health check",
  "router.occupant.overline": "PORT RECOVERY",
  "router.occupant.heading": "Inspect the port occupant",
  "router.occupant.inspecting": "Safely inspecting the occupant...",
  "router.occupant.process": "Process",
  "router.occupant.pid": "PID",
  "router.occupant.executable": "Complete executable path",
  "router.occupant.forceAction": "Force terminate occupant",
  "router.occupant.retry": "Retry inspection",
  "router.occupant.error.not-owned":
    "This process belongs to another user. The app will not request elevation or terminate it.",
  "router.occupant.error.unverifiable":
    "The occupant identity cannot be verified completely, so it cannot be terminated safely.",
  "router.occupant.error.protected":
    "This process is protected by the desktop lifecycle and cannot be terminated through port recovery.",
  "router.occupant.error.changed":
    "The port occupant changed or the confirmation expired. Inspect it again before confirming.",
  "router.occupant.error.permissionDenied":
    "Termination permission was denied after inspection. Stop the process from its original privilege context and inspect again.",
  "router.occupant.error.terminationFailed":
    "The termination request did not end the process. No router start was attempted.",
  "router.occupant.error.releaseTimeout":
    "The process changed, but the app could not confirm that the port was released. Inspect the current occupant before continuing.",
  "router.occupant.error.temporary":
    "The occupant cannot be inspected right now. No termination request was sent.",
  "router.occupant.reason.serviceManaged":
    "A system service manages this process. Stop every listed service through its supervisor before retrying.",
  "router.occupant.reason.insufficientPrivilege":
    "Terminate access was denied by the current privilege level or OS protection such as Windows PPL; the app cannot reliably distinguish these cases. Exit the process normally from its owning context or use the system process manager. Do not run the desktop app as administrator or root.",
  "router.occupant.reason.differentUser":
    "This process belongs to another user. Ask that user or an administrator to stop it; the desktop app will not elevate.",
  "router.occupant.reason.protectedProcess":
    "This target is protected by a known application lifecycle and cannot be terminated through port recovery. Resolve its owning application or lifecycle manager instead.",
  "router.occupant.reason.identityUnavailable":
    "The process identity cannot be verified reliably, so destructive recovery is unavailable.",
  "router.occupant.supervisor.windows":
    "Open services.msc or run each shown sc.exe command in Administrator PowerShell. Shared hosts require stopping every listed Windows Service separately.",
  "router.occupant.supervisor.systemdUser":
    "Stop the identified user service from the same login session.",
  "router.occupant.supervisor.systemdSystem":
    "Stop the identified system service from an authorized terminal.",
  "router.occupant.supervisor.generic":
    "Stop the service in its system supervisor, then retry inspection. No supervisor identifier was inferred.",
  "router.occupant.copyCommand": "Copy command",
  "router.occupant.commandCopied": "Command copied",
  "router.occupant.commandCopyFailed": "Unable to copy the command",
  "router.occupant.observation.observing":
    "Confirming that the port remains released",
  "router.occupant.observation.released": "The port remains released",
  "router.occupant.observation.reoccupied":
    "A replacement process or supervisor reoccupied the port",
  "router.occupant.observation.termination-ineffective":
    "The termination request did not end the original process",
  "router.occupant.observation.replacement":
    "A replacement process now occupies the port",
  "router.occupant.observation.supervisorGuidance":
    "If a supervisor restarted the process, identify and stop the responsible service in Service Control Manager (SCM), systemd unit, or launchd job before retrying. The app does not guess supervisor identifiers.",
  "router.occupant.dialogOverline": "IRREVERSIBLE ACTION",
  "router.occupant.dialogTitle": "Confirm force termination",
  "router.occupant.warning":
    "Termination is immediate and will not attempt a graceful exit first. Unsaved data in this process may be lost.",
  "router.occupant.pidOnlyWarning":
    "Windows did not verify this process's identity, owner, start time, or executable. The manager will recheck that the same port is still owned by the same PID immediately before termination, but PID reuse and unreadable managed-router state leave residual risk. Termination is immediate, and unsaved data may be lost.",
  "router.occupant.cancel": "Cancel",
  "router.occupant.confirm": "Force terminate",
  "router.occupant.terminating": "Terminating...",
  "router.next": "NEXT",
  "router.agentNotice":
    "When the router is available, go to Agents to generate a configuration preview. Files are never changed automatically.",
  "router.goToAgents": "Go to Agent configuration",
  "logs.error.load": "Unable to read recent logs.",
  "logs.error.open": "Unable to open the log location.",
  "logs.error.copy": "Unable to copy the diagnostic summary.",
  "logs.opened": "Log location opened.",
  "logs.copied": "Safely filtered diagnostic summary copied.",
  "logs.copiedSnapshot": "Local diagnostic snapshot copied.",
  "logs.overline": "BOUNDED EVENT STREAM",
  "logs.heading": "Most recent {count} lines",
  "logs.refresh": "Refresh",
  "logs.openLocation": "Open log location",
  "logs.copyDiagnostics": "Copy diagnostic summary",
  "logs.exportBundle": "Export log bundle",
  "logs.loading": "Reading bounded range...",
  "logs.empty": "No router logs",
  "logs.emptyApp": "No application events",
  "logs.source": "Source",
  "logs.source.router": "Router",
  "logs.source.app": "Application",
  "logs.filter.level": "Level",
  "logs.filter.component": "Component",
  "logs.filter.all": "All",
  "logs.level.error": "Error",
  "logs.level.warn": "Warning",
  "logs.level.info": "Info",
  "logs.level.debug": "Debug",
  "logs.component.lifecycle": "Lifecycle",
  "logs.component.updater": "Updates",
  "logs.component.router": "Router",
  "logs.component.command": "Commands",
  "logs.component.settings": "Settings",
  "logs.component.credential": "Credential",
  "logs.component.identity": "Identity",
  "logs.component.agent": "Agent",
  "logs.component.workbench": "Images",
  "logs.boundary":
    "Only the bounded log tail is shown; the full file is not read.",
  "settings.error.load": "Some settings could not be loaded. Try again later.",
  "settings.error.autostart": "Unable to change current-user startup settings.",
  "settings.error.autostartInit":
    "Startup registration did not finish. You can retry the switch here.",
  "settings.error.uninstall":
    "Unable to prepare for uninstall. Startup settings were not changed.",
  "settings.autostartChanged": "Startup setting updated.",
  "settings.on": "ON",
  "settings.off": "OFF",
  "settings.overline": "CURRENT-USER PREFERENCES",
  "settings.heading": "Desktop control panel",
  "settings.general": "General",
  "settings.account": "Account & authentication",
  "settings.autostart": "Launch at login",
  "settings.autostartDescription":
    "Launch the desktop application after login. Enabled by default on first launch and available to disable at any time.",
  "settings.language": "Interface language",
  "settings.languageDescription":
    "Only the language preference is saved in local browser storage.",
  "settings.chinese": "简体中文",
  "settings.english": "English",
  "settings.theme": "Appearance",
  "settings.themeDescription":
    "The appearance theme is saved only in local browser storage.",
  "settings.theme.warm": "Warm sand",
  "settings.theme.light": "Light",
  "settings.theme.dark": "Dark",
  "settings.components": "Version",
  "settings.appVersion": "Application version",
  "settings.externalRouter":
    "Reused external router (historical CLI installation)",
  "settings.locations": "Storage locations",
  "settings.dataLocation": "Application data",
  "settings.logLocation": "Log directory",
  "settings.unavailable": "Unavailable",
  "update.checkAction": "Check for updates",
  "update.checking": "Checking...",
  "update.currentVersion": "Current version",
  "update.latestVersion": "Latest version",
  "update.available": "Update available",
  "update.current": "You have the latest version",
  "update.statusUnavailable": "Update status is not available yet",
  "update.publishedAt": "Published: {date}",
  "update.releaseNotes": "Release notes",
  "update.historyAction": "Release history",
  "update.historyClose": "Close",
  "update.historyEmpty": "This build does not include a release history.",
  "update.viewOnGitHub": "View releases on GitHub",
  "update.githubOpenFailed":
    "The GitHub releases page could not be opened. Try again later.",
  "update.releaseNotesMissing":
    "This update has no release notes, so the changes cannot be reviewed here before install. You can still continue.",
  "update.installAction": "Install and restart",
  "update.installing": "Downloading...",
  "update.installConfirm":
    "CodeasierRouter {version} will be downloaded and installed, then the application will restart. Continue?",
  "update.installConfirmTitle": "Install update",
  "update.installConfirmAction": "Continue install",
  "update.downloadProgress": "Update download progress",
  "update.progressKnown": "Downloaded {downloaded} / {total} bytes",
  "update.progressUnknown": "Downloaded {downloaded} bytes",
  "update.restarting": "Update installed. Restarting...",
  "update.error.check": "Unable to check for updates. Try again later.",
  "update.error.install":
    "Unable to download or install the update ({code}). The current version was not changed; try again.",
  "update.error.restartBlocked":
    "The update was installed. Restart the application manually to finish.",
  "settings.prepareTitle": "Prepare for uninstall",
  "settings.prepareDescription":
    "Remove current-user autostart and exit the application. Delete the application only after it exits. Agent configurations, backups, logs, and diagnostic state are not changed.",
  "settings.prepareAction": "Prepare and exit",
  "settings.prepareConfirm":
    "This will remove current-user autostart and exit CodeasierRouter. Continue?",
  "settings.prepareConfirmTitle": "Prepare for uninstall",
  "settings.prepareConfirmAction": "Continue uninstall",
  "dialog.cancel": "Cancel",
  "apikey.overline": "ONE PERSON / ONE DEVICE / ONE KEY",
  "apikey.heading": "Access credential",
  "apikey.status.saved": "Configured",
  "apikey.status.absent": "Not configured",
  "apikey.status.loading": "Reading credential status",
  "apikey.status.note":
    "The desktop interface reads only this summary. It cannot read the saved key back.",
  "apikey.fingerprint": "Fingerprint",
  "apikey.savedAt": "Saved at",
  "apikey.label": "API key",
  "apikey.input.placeholder": "Paste a new API key",
  "apikey.show": "Show",
  "apikey.hide": "Hide",
  "apikey.save": "Save key",
  "apikey.replace": "Replace key",
  "apikey.delete": "Delete saved key",
  "apikey.deleteConfirm.title": "Delete this API key?",
  "apikey.deleteConfirm.description":
    "The local router and Agents will no longer be able to use this credential. The key contents are never read back or displayed.",
  "apikey.deleteConfirm.confirm": "Delete key",
  "apikey.deleteConfirm.cancel": "Cancel",
  "apikey.saving": "Saving...",
  "apikey.deleting": "Deleting...",
  "apikey.explainer.usage.heading": "Where it is used",
  "apikey.explainer.usage.agentFiles":
    "Writing credential configuration for Claude Code, OpenCode, and Codex.",
  "apikey.explainer.usage.catalog":
    "Fetching the available model catalog through the local router.",
  "apikey.storage.label": "Storage location",
  "apikey.explainer.storage.note":
    "Unix file permissions are fixed at 0600. Windows uses the current-user data directory access controls.",
  "apikey.path.loading": "Reading storage location...",
  "apikey.error.length": "The key must be non-empty and no larger than 16 KiB.",
  "apikey.error.io":
    "The credential file could not be read or written. Try again.",
  "apikey.error.invalid": "The credential file is corrupt. Save the key again.",
  "apikey.error.lock":
    "Another credential operation is active. Try again shortly.",
  "apikey.error.load": "The credential status could not be loaded. Try again.",
  "apikey.usage.overline": "THIS KEY",
  "apikey.usage.note":
    "Counts only the saved key, queried through the local router. The interface never reads the key back. Calendar windows start at 08:00 Beijing time (UTC day / ISO week / month boundaries). Provider limits do not change with the usage period.",
  "apikey.usage.periodGroup.rolling": "Rolling",
  "apikey.usage.periodGroup.calendar": "Calendar",
  "apikey.usage.period.1h": "Last 1 hour",
  "apikey.usage.period.12h": "Last 12 hours",
  "apikey.usage.period.24h": "Last 24 hours",
  "apikey.usage.period.7d": "Last 7 days",
  "apikey.usage.period.30d": "Last 30 days",
  "apikey.usage.period.today": "Today (from 08:00)",
  "apikey.usage.period.this_week": "This week (from Mon 08:00)",
  "apikey.usage.period.this_month": "This month (from the 1st 08:00)",
  "apikey.usage.refresh": "Refresh usage",
  "apikey.usage.refreshing": "Refreshing...",
  "apikey.usage.needKey":
    "Save an API key to see requests, tokens, and cost for this device.",
  "apikey.usage.loading": "Reading usage",
  "apikey.usage.empty": "No usage was recorded for the selected period.",
  "apikey.usage.asOf": "As of (Beijing time)",
  "apikey.usage.metric.requests": "Requests",
  "apikey.usage.metric.tokens": "Tokens",
  "apikey.usage.metric.prompt": "Input",
  "apikey.usage.metric.completion": "Output",
  "apikey.usage.metric.cost": "Cost",
  "apikey.usage.quota.heading": "Quota",
  "apikey.usage.quota.unlimited": "Unlimited",
  "apikey.usage.quota.remaining": "Remaining",
  "apikey.usage.quota.resets": "Resets (Beijing time)",
  "apikey.usage.quotas.heading": "Provider limits",
  "apikey.usage.quotas.provider.all": "All providers",
  "apikey.usage.quotas.period.day": "Daily",
  "apikey.usage.quotas.period.week": "Weekly",
  "apikey.usage.quotas.period.month": "Monthly",
  "apikey.usage.models.heading": "By model",
  "apikey.usage.models.model": "Model",
  "apikey.usage.pagination.label": "Model table pagination",
  "apikey.usage.pagination.prev": "Previous page",
  "apikey.usage.pagination.next": "Next page",
  "apikey.usage.pagination.summary": "Page {page} of {total}",
  "apikey.usage.quotas.note":
    "Provider limits reset on each provider's own window and do not follow the usage period.",
  "apikey.usage.filter.label": "Filter models",
  "apikey.usage.filter.all": "All models",
  "apikey.usage.filter.summary": "{count} / {total} selected",
  "apikey.usage.filter.empty": "No usage matches the selected models.",
  "apikey.usage.error.unavailable":
    "The service does not provide usage data yet.",
  "apikey.usage.error.auth":
    "Usage could not be authorized. Confirm that the saved key is still valid.",
  "apikey.usage.error.invalid": "The usage response could not be used.",
  "apikey.usage.error.request": "Usage could not be loaded. Try again.",
  "apikey.usage.error.router":
    "The local router is not ready, so usage cannot be loaded.",
  "apikey.usage.error.load": "Usage could not be loaded. Try again.",
  "agents.overview.refresh": "Detect again",
  "agents.overview.refreshing": "Detecting again",
  "agents.overview.stale": "Status may be out of date. Detect again.",
  "agents.configuration.invalid": "Invalid configuration",
  "agents.configuration.readonly": "Not writable",
  "agents.configuration.configured": "Configured",
  "agents.configuration.create": "Ready to create",
  "agents.configuration.ready": "Ready to configure",
  "agents.action.configure": "Configure {agent}",
  "agents.action.edit": "Edit {agent} configuration",
  "agents.action.create": "Generate {agent} configuration",
  "agents.issue.credential.notFound": "No API key has been saved.",
  "agents.issue.credential.invalid":
    "The saved API key is malformed. Save it again.",
  "agents.issue.credential.io":
    "Credential storage is unavailable. Try again later.",
  "agents.issue.credential.locked":
    "Credential storage is in use. Wait for the current operation to finish and try again.",
  "agents.issue.credential.unavailable":
    "Credential storage is unavailable. Try again later.",
  "agents.issue.auth": "The saved API key was rejected by the model service.",
  "agents.issue.discovery":
    "The model catalog is temporarily unavailable. Try again.",
  "agents.issue.manager":
    "The local manager is temporarily unavailable. Try again or restart the app.",
  "agents.issue.unknown": "Unable to start configuration ({code}).",
  "agents.issue.toApiKeys": "Go to API key",
  "agents.issue.replaceApiKey": "Replace API key",
  "agents.issue.retry": "Retry {agent}",
  "agents.operation.create": "Create",
  "agents.operation.replace": "Replace",
  "agents.operation.delete": "Delete",
  "agents.operation.backup": "Backup",
  "agents.operation.preserve": "Preserve unmanaged configuration",
  "agents.mode.merge": "Merge",
  "agents.mode.rebuild": "Rebuild",
  "agents.detection.invalid": "Invalid configuration",
  "agents.detection.readonly": "Not writable",
  "agents.detection.configured": "Configured",
  "agents.detection.ready": "Ready",
  "agents.detection.create": "Ready to create",
  "agents.guidance.invalid": "Fix the {format} syntax in {path}, then refresh.",
  "agents.guidance.readonly":
    "Restore current-user write access to the configuration directory.",
  "agents.guidance.configured":
    "Local managed fields are complete; discover models to verify current authorization before updating.",
  "agents.guidance.ready":
    "Configuration can be generated; previewing does not write files.",
  "agents.recovery.guidance.eligible":
    "This invalid configuration can be backed up and rebuilt from a clean managed configuration.",
  "agents.recovery.guidance.ineligible":
    "Automatic rebuild is unavailable. Resolve the reason shown here, then refresh detection.",
  "agents.recovery.toggle": "Back up and rebuild {agent}",
  "agents.recovery.warning":
    "Unrelated settings, comments, formatting, and valid companion-file metadata will not be preserved.",
  "agents.recovery.reason.syntaxInvalid":
    "The configuration syntax is invalid.",
  "agents.recovery.reason.unsupportedStructure":
    "The configuration structure cannot be rebuilt safely.",
  "agents.recovery.reason.unreadable":
    "The configuration file cannot be read by the current user.",
  "agents.recovery.reason.oversized":
    "The configuration file exceeds the supported size limit.",
  "agents.recovery.reason.nonRegular":
    "The configuration path is not a regular file.",
  "agents.recovery.reason.linked":
    "A linked file cannot be rebuilt automatically.",
  "agents.recovery.reason.notWritable":
    "The configuration file is not writable by the current user.",
  "agents.recovery.reason.parentUnavailable":
    "The configuration directory is unavailable or not writable.",
  "agents.recovery.reason.transactionPending":
    "A previous configuration transaction requires recovery first.",
  "agents.recovery.reason.writesDisabled":
    "Agent configuration writes are disabled in this environment.",
  "agents.recovery.reason.unknown":
    "Automatic rebuild is unavailable for this configuration.",
  "agents.migration": "JSONC -> JSON migration",
  "agents.sourceFile": "Source file {path}",
  "agents.migrationWarning":
    "Comments and original formatting will not be preserved; the JSONC file is backed up as sensitive data first.",
  "agents.fileOperations": "File operations",
  "agents.preserve": "Preserve: {items}",
  "agents.keyFile":
    "This file will save the supplied API key; its value is never shown in the preview.",
  "agents.sensitiveBackup": "SENSITIVE BACKUP",
  "agents.backupWarning":
    "Backups may contain old keys. They remain beside the original and must be protected as sensitive files.",
  "agents.error.detect":
    "Agent detection failed. Confirm the manager is available and retry.",
  "agents.error.selection": "Select at least one configurable Agent.",
  "agents.previewRefreshed":
    "Files changed and the preview was refreshed. Review it again before continuing.",
  "agents.error.invalid":
    "The target configuration is invalid. No files were changed. Fix it and refresh detection.",
  "agents.error.preview":
    "Unable to generate a preview. No files were changed. Refresh detection and retry.",
  "agents.error.preview.configInvalid":
    "The existing Agent configuration cannot be read or is malformed. Fix the file and refresh detection ({code}).",
  "agents.error.preview.notWritable":
    "The Agent configuration path is not writable. Check file and directory permissions, then retry ({code}).",
  "agents.error.preview.agentNotFound":
    "The selected Agent is no longer available. Refresh detection and select it again ({code}).",
  "agents.error.preview.modelState":
    "The Agent model-management state is damaged. Restart the application and retry ({code}).",
  "agents.error.preview.busy":
    "Another Agent configuration operation is in progress. Retry shortly ({code}).",
  "agents.error.preview.timeout":
    "Generating the preview timed out. Confirm no other configuration operation is running, then retry ({code}).",
  "agents.error.preview.manager":
    "The local manager could not generate the preview. Restart the application and retry ({code}).",
  "agents.error.preview.unknown":
    "Unable to generate a preview. No files were changed. Refresh detection and retry ({code}).",
  "agents.error.write":
    "Write failed. The transaction did not complete; review the result and retry with the saved credential.",
  "agents.error.previewStale":
    "Files changed after preview. Detection was refreshed; select the Agents and review a new preview.",
  "agents.error.backupFailed":
    "Backup failed before replacement. No target file was changed.",
  "agents.error.rolledBack":
    "Writing failed, and all changed targets were restored from rollback backups.",
  "agents.error.rollbackFailed":
    "Rollback could not be completed. Agent writes are disabled until recovery is resolved.",
  "agents.overline": "Pick models / Pick Agents / Configure / Write",
  "agents.heading": "Model configuration workbench",
  "agents.currentStage": "Current stage {stage}",
  "agents.stage.credential": "Credential",
  "agents.stage.discover": "Discover",
  "agents.stage.configure": "Configure",
  "agents.stage.preview": "Preview",
  "agents.stage.write": "Write",
  "agents.stage.result": "Result",
  "agents.card.details": "Path and diagnostic details",
  "agents.continue": "Continue to model discovery",
  "agents.credentialHeading": "Discover models with the saved key",
  "agents.credentialNote":
    "Model discovery and configuration writes load the key temporarily from the desktop credential store. The page cannot read its plaintext value back.",
  "agents.discover": "Discover models",
  "agents.discovering":
    "Discovering models through the trusted local router...",
  "agents.error.auth":
    "The model service rejected the saved key. Replace it in API key management.",
  "agents.error.discovery":
    "Model discovery failed. Check the router and upstream, then retry.",
  "agents.error.catalogStale":
    "The catalog expired or a selected model disappeared. Discover models again with the saved key.",
  "agents.error.flowExpired":
    "The model-discovery session expired. Discover models again with the saved key.",
  "agents.error.config": "Model configuration is invalid: {detail}",
  "agents.error.config.catalogModel":
    "A selected model is not in the current catalog. Refresh discovery and select it again.",
  "agents.error.config.baseModel":
    "A selected model has an invalid format. Select it again.",
  "agents.error.config.name": "Model display names cannot be empty.",
  "agents.error.config.contextConflict":
    "Claude's numeric context window cannot be combined with a role's 1M context mode.",
  "agents.error.config.outputLimit":
    "Claude's maximum output tokens must be less than its context window.",
  "agents.error.config.integerRelationship":
    "The model token limits are inconsistent.",
  "agents.error.config.contextWindow":
    "The context window must be a positive integer.",
  "agents.error.config.positiveInteger":
    "The token limit must be a positive integer.",
  "agents.error.config.extra":
    "Advanced configuration contains a field that cannot be managed.",
  "agents.error.config.fallback":
    "The model configuration does not meet the requirements. Refresh discovery and select the models again.",
  "agents.error.import":
    "This canonical JSON model configuration could not be imported.",
  "agents.error.export":
    "The canonical model configuration could not be exported.",
  "agents.imported": "Canonical model configuration imported and validated.",
  "agents.commonCatalog": "Common model catalog",
  "agents.modelCount": "{count} available models",
  "agents.catalogSearch": "Search models",
  "agents.catalogLabel": "Available model catalog",
  "agents.catalogEmptySearch": "No matching models",
  "agents.existingDrift":
    "Managed existing configuration has drifted: {agents}",
  "agents.unavailableModels":
    "Existing {agent} models are unavailable and require a new selection: {models}",
  "agents.initializationSource": "{agent} initialized from {source}",
  "agents.source.existing": "existing configuration",
  "agents.source.preset": "recommended preset",
  "agents.presetUnavailable":
    "The recommended {agent} preset is unavailable because these models are not in the current catalog: {models}",
  "agents.opencodeModels": "Selected OpenCode models",
  "agents.primaryModel": "Primary model",
  "agents.roleModel": "{role} model",
  "agents.activeModel": "Active model",
  "agents.defaultModel": "Default model",
  "agents.chooseModel": "Choose a model explicitly",
  "agents.inheritPrimary": "{role} inherits primary",
  "agents.enableFable": "Enable Fable",
  "agents.advancedExtra": "Advanced constrained extra",
  "agents.extraJson": "{agent} extra JSON object",
  "agents.formatJson": "Format JSON",
  "agents.extraValid": "Object is valid; the manager remains authoritative.",
  "agents.unset": "Unset (omitted)",
  "agents.reasoningEffort": "Reasoning effort",
  "agents.reasoningSummary": "Reasoning summary",
  "agents.verbosity": "Verbosity",
  "agents.displayName": "Display name",
  "agents.contextMode": "Context mode",
  "agents.contextStandard": "Standard",
  "agents.context1m": "1M",
  "agents.claudeContextWindow": "Claude context window",
  "agents.claudeMaxOutputTokens": "Claude max output tokens",
  "agents.contextLimit": "Context limit",
  "agents.outputLimit": "Output limit",
  "agents.contextWindow": "Context window",
  "agents.compactLimit": "Auto compact token limit",
  "agents.compactScope": "Auto compact scope",
  "agents.modalities.input": "Input modalities",
  "agents.modalities.output": "Output modalities",
  "agents.interleaved": "Interleaved reasoning field",
  "agents.optionsJson": "Model options JSON",
  "agents.variantsJson": "Variants JSON",
  "agents.modelExtraJson": "Model extra JSON",
  "agents.importConfig": "Import canonical config",
  "agents.exportConfig": "Export canonical config",
  "agents.fragments": "Redacted managed fragments",
  "agents.effects": "File, backup, and state effects",
  "agents.effect.agent": "Agent",
  "agents.effect.role": "Role",
  "agents.effect.path": "Target path",
  "agents.effect.backupPattern": "Planned backup path",
  "agents.effect.preserves": "Preserves:",
  "agents.effect.warning": "Warning:",
  "agents.approveDrift": "Approve replacing drifted managed namespaces",
  "agents.approveCodexAuth":
    "Approve switching Codex to file-backed API-key auth",
  "agents.backToConfigure": "Back to configuration",
  "agents.selectionNote":
    "Only selected Agents enter the structured preview; detection does not write files.",
  "agents.detecting": "Detecting...",
  "agents.refresh": "Refresh detection",
  "agents.loading": "Reading detection state...",
  "agents.noResult": "No detection result returned",
  "agents.mainConfig": "Main configuration",
  "agents.notLocated": "Not located",
  "agents.authFile": "Authentication file",
  "agents.format": "Format",
  "agents.notApplicable": "N/A",
  "agents.file": "File",
  "agents.exists": "Exists",
  "agents.pendingCreate": "To be created",
  "agents.permission": "Permission",
  "agents.writable": "Writable by current user",
  "agents.routerConfig": "Router configuration",
  "agents.notConfigured": "Not configured",
  "agents.selected": "Selected",
  "agents.select": "Select this Agent",
  "agents.selectAgent": "Select {agent}",
  "agents.selectedCount": "{count} Agents selected",
  "agents.generatePreview": "Generate write preview",
  "agents.previewClaude":
    "Switch to Claude Code to resolve pending models or roles.",
  "agents.previewScores":
    "Claude Code: {models} lack capability scores. Assign them manually or exclude them from automatic ranking in the model compatibility and scores section.",
  "agents.previewRoles":
    "Claude Code: choose selected models that support anthropic-messages for these roles: {roles}.",
  "agents.previewDsh": "Correct the marked fields on the dsh tab.",
  "agents.fileCount": "{count} files",
  "agents.approvalBoundary": "APPROVAL BOUNDARY",
  "agents.reviewScope": "Review change scope",
  "agents.oneTimeCredential": "Saved credential",
  "agents.reviewNote":
    "The saved API key is loaded only for the approved write. No files have been changed yet.",
  "agents.reviewSensitiveBackup": "Sensitive backups",
  "agents.reviewBackup":
    "Existing-file backups may contain old keys. Protect them like the original configuration.",
  "agents.approve": "I reviewed and approve",
  "agents.cancelDetection": "Cancel and return to detection",
  "agents.keyNote":
    "The saved key is loaded only for this controlled write request; the page does not reveal or log it.",
  "agents.executing": "Executing transaction...",
  "agents.write": "Write selected Agents",
  "agents.rebuildConfirm.overline": "DESTRUCTIVE CONFIRMATION",
  "agents.rebuildConfirm.title": "Confirm backup and rebuild",
  "agents.rebuildConfirm.description":
    "Only these Agents will be approved for destructive rebuild:",
  "agents.rebuildConfirm.cancel": "Cancel",
  "agents.rebuildConfirm.confirm": "Back up and rebuild",
  "agents.cancelKey": "Cancel write",
  "agents.transactionComplete": "TRANSACTION COMPLETE",
  "agents.resultHeading": "Agent configuration result",
  "agents.resultNote":
    "These paths come from the manager transaction result; no credential value is displayed.",
  "agents.success": "Success",
  "agents.failure": "Failed",
  "agents.rolledBack": "This change was rolled back",
  "agents.errorCode": "Error code: {code}",
  "agents.changed": "Changed",
  "agents.backups": "Backup created",
  "agents.none": "None",
  "agents.rollbackBackup": "Rollback diagnostic backups",
  "agents.finish": "Finish and refresh detection",
  "agents.panel.back": "Back to Agent overview",
  "agents.panel.previewLoading": "Generating write preview...",
  "agents.panel.reloading": "Reloading Agent configuration...",
  "agents.panel.readonly":
    "This Agent configuration cannot be edited right now.",
  "agents.panel.blockedDirty":
    "External configuration state changed and this draft can no longer be edited. Export or discard it first.",
  "agents.panel.retry": "Retry",
  "agents.panel.discard": "Discard draft",
  "agents.panel.reloadFailed": "Reload after write failed ({code}).",
  "agents.panel.operationFailed": "Operation failed ({code}).",
  "agents.panel.writeComplete": "Configuration was written successfully.",
  "agents.panel.refreshFailed":
    "Refresh failed ({code}); the current draft is preserved.",
  "agents.panel.refreshConflict":
    "The on-disk configuration changed. Keep this draft or load the on-disk configuration.",
  "agents.panel.keepDraft": "Keep current draft",
  "agents.panel.importedSource": "Imported configuration",
  "agents.panel.continueEditing": "Dismiss result and continue editing",
  "agents.panel.status": "PANEL STATUS",
  "agents.panel.unsaved": "Unsaved changes",
  "agents.panel.ready": "Configuration synchronized",
  "agents.panel.previewSteps":
    "Generate a preview, review file effects and approvals, then write the configuration.",
  "agents.panel.configurationState": "Configuration state",
  "agents.leave.overline": "UNSAVED AGENT DRAFT",
  "agents.leave.title": "Discard changes and leave?",
  "agents.leave.description":
    "This Agent configuration has unsaved changes. They will be lost if you leave.",
  "agents.leave.busy":
    "An Agent configuration operation is in progress. Wait for it to finish before leaving.",
  "agents.leave.cancel": "Keep editing",
  "agents.leave.confirm": "Discard and leave",
  "agents.cleanup.action": "Clean up managed {agent} configuration",
  "agents.cleanup.overline": "PER-AGENT CLEANUP / BACKUP FIRST / KEY-FREE",
  "agents.cleanup.heading": "Clean up managed {agent} configuration",
  "agents.cleanup.loading": "Generating cleanup preview...",
  "agents.cleanup.keyFree":
    "This operation does not read the API key or contact the model catalog or router service.",
  "agents.cleanup.review": "Confirm cleanup boundary",
  "agents.cleanup.removedPaths": "Managed settings to remove",
  "agents.cleanup.fileEffects": "File, backup, and state effects",
  "agents.cleanup.authRemoved":
    "Authentication settings in the Agent files will be removed.",
  "agents.cleanup.globalKeyRetained":
    "The global API key saved by the desktop will not be removed.",
  "agents.cleanup.backupsRetained":
    "Historical and new backups remain in place; cleanup does not delete them. Some Agent backups may contain credentials or old keys.",
  "agents.cleanup.approveDrift":
    "Approve cleanup of drifted managed namespaces",
  "agents.cleanup.write": "Back up and clean up",
  "agents.cleanup.writing": "Backing up and cleaning up...",
  "agents.cleanup.stale":
    "Files changed after preview. Cleanup has not run; generate a new preview.",
  "agents.cleanup.ambiguous":
    "Cleanup delivery could not be confirmed ({code}). Its outcome is unknown; generate a new preview before taking another action.",
  "agents.cleanup.repreview": "Re-preview cleanup",
  "agents.cleanup.failed": "Cleanup failed ({code}).",
  "agents.cleanup.retryPreview": "Retry preview",
  "agents.cleanup.retryWrite": "Retry cleanup",
  "agents.cleanup.completeOverline": "CLEANUP TRANSACTION COMPLETE",
  "agents.cleanup.complete": "Cleanup complete",
  "agents.cleanup.completeNote":
    "Cleanup is complete; historical backups remain in place.",
  "agents.cleanup.finish": "Finish and return to Agent overview",
  "agents.cleanup.diagnostic.modelStateInvalid":
    "The desktop-saved Agent management state cannot be verified. Restart the app; if this persists, inspect the configuration manually.",
  "agents.cleanup.diagnostic.writesDisabled":
    "Agent configuration writes are unavailable. Recover the pending transaction or restart the app first.",
  "images.brand": "Chat images",
  "images.history.expand": "Show conversation history",
  "images.history.collapse": "Hide conversation history",
  "images.newConversation": "New conversation",
  "images.newConversationShort": "New chat",
  "images.dial.chat": "Chat",
  "images.dial.image": "Image",
  "images.uploadShort": "Upload",
  "images.composerInputHint":
    "Describe a scene, or just chat. Enter sends, Shift+Enter breaks the line",
  "images.deleteConversation": "Delete conversation",
  "images.deleteConfirmTitle": "Delete this conversation?",
  "images.deleteConfirm":
    "Messages in this conversation will be removed, and unreferenced images will be deleted.",
  "images.deleteCancel": "Cancel",
  "images.deleteAction": "Delete",
  "images.emptyTitle": "What do you want to draw?",
  "images.emptyBody":
    "Say “draw a…”, or tap Imagine. You can also quote a previous image or upload one, then say “make it a night scene.”",
  "images.suggestions": "Suggestions",
  "images.chip.cat": "Draw an orange cat on a windowsill",
  "images.chip.cat.label": "Windowsill cat",
  "images.chip.edit": "Change the background into a rainy neon night",
  "images.chip.edit.label": "Rain alley",
  "images.chip.poster": "Make a square poster",
  "images.chip.poster.label": "Film breakfast",
  "images.chip.arch":
    "Isometric technical illustration: modern microservices cloud architecture on clean white background. Client apps on the left, API gateway and auth in the center with order/inventory/billing services and load balancers, database cluster and cache on the right. Sharp lines, soft shadows, slate blue and teal accents, editorial publishing quality.",
  "images.chip.arch.label": "Microservices Cloud",
  "images.chip.arch.desc":
    "Isometric engineering diagram of services, gateway, and database",
  "images.chip.cicd":
    "Isometric 3D illustration: modern CI/CD software factory. Developer pushes git commits onto conveyor belt across test, build, security, release stages. Clean vector 3D style, slate and mint green palette, sharp edges.",
  "images.chip.cicd.label": "CI/CD Pipeline",
  "images.chip.cicd.desc":
    "Automated build, test, security, and deployment factory scene",
  "images.chip.aiPair":
    "Cinematic close-up: AI pair programming workstation. Ultrawide monitor showing code editor with TypeScript and AI sidebar with diff highlights. Developer hands on mechanical keyboard, warm ambient light, editorial tech photography.",
  "images.chip.aiPair.label": "AI Pair Programming",
  "images.chip.aiPair.desc":
    "Ultrawide IDE with AI code diffs and holographic suggestions",
  "images.who.you": "You",
  "images.who.assistant": "Assistant",
  "images.conn.ok": "Connected",
  "images.conn.checking": "Checking",
  "images.conn.blocked": "Not ready",
  "images.conn.busy": "In progress",
  "images.referenceChip": "Reference attached",
  "images.clearReferenceShort": "Remove reference",
  "images.chatModel": "Chat model",
  "images.imageModel": "Image model",
  "images.size": "Size",
  "images.size.square": "1:1",
  "images.size.landscape": "16:9",
  "images.size.portrait": "9:16",
  "images.send": "Send",
  "images.imagine": "Imagine",
  "images.stop": "Stop",
  "images.composerPlaceholder": "Describe what you want to chat about or draw",
  "images.composerHint":
    "Enter sends, Shift+Enter breaks the line. Quote an image or upload one, then say how to change it. Imagine skips the chat and generates.",
  "images.upload": "Upload reference",
  "images.clearReference": "Remove reference",
  "images.quote": "Use this image",
  "images.regenerate": "Regenerate",
  "images.save": "Save image",
  "images.referenceLabel": "Reference for this conversation",
  "images.editWarning":
    "This model is not verified for reference edits, so the gateway may ignore the image. The request still uses your selected model and will not switch to gpt-image-2.",
  "images.storageNotice":
    "Conversations and images are stored unencrypted in the image-workbench folder under the app data directory. Delete a conversation or uninstall the app to remove them.",
  "images.limits":
    "Text is limited to 20 KiB. Reference images must be static PNG, JPEG, or WebP and at most 20 MiB after decode.",
  "images.phase.requesting": "Connecting",
  "images.phase.thinking": "Writing a reply",
  "images.phase.imaging": "Generating an image",
  "images.status.running": "Generating",
  "images.status.succeeded": "Done",
  "images.status.failed": "Failed",
  "images.status.cancelled": "Cancelled",
  "images.status.interrupted": "Unfinished",
  "images.live.banner":
    "This browser mock talks to 127.0.0.1:19099. Conversations stay in this page only. If the desktop already saved a key, Vite injects it locally; otherwise paste one on the API key page. This path does not use the Tauri trusted channel.",
  "images.ready.ok": "Workbench is ready",
  "images.ready.checking":
    "Checking 127.0.0.1:19099. The first model catalog fetch can take about 15 seconds…",
  "images.ready.noCredential":
    "No API key is saved. Save one on the key page before sending.",
  "images.refreshReady": "Check again",
  "images.ready.router":
    "The local router is not ready. Start it and wait for a healthy check before sending.",
  "images.ready.catalog":
    "The model catalog is unavailable, so sending is disabled.",
  "images.ready.modelMissing":
    "This conversation's chat or image model is not in the current catalog. Choose a catalog item; nothing is auto-selected.",
  "images.ready.storeCorrupt":
    "Local conversation storage cannot be read. You can rebuild an empty workbench; existing data will not be overwritten automatically.",
  "images.ready.storeIncompatible":
    "Local conversations were written by a newer app. Update the app first; existing data will not be overwritten automatically.",
  "images.ready.busy": "A chat-and-image operation is already running.",
  "images.ready.unknown": "The workbench cannot send yet.",
  "images.error.busy": "Another operation is running. The draft is unchanged.",
  "images.error.empty": "Enter text or attach a reference image.",
  "images.error.tooLarge": "The text exceeds the 20 KiB limit.",
  "images.error.imageInvalid":
    "Only static PNG, JPEG, or WebP images are accepted.",
  "images.error.imageTooLarge":
    "The image exceeds the size or pixel limit and was not imported.",
  "images.error.noReference":
    "This edit needs a reference image in this conversation.",
  "images.error.cancelled": "Stopped.",
  "images.error.interrupted":
    "The previous operation did not finish and will not retry automatically.",
  "images.error.chatFailed":
    "The chat request failed, so image generation did not start.",
  "images.error.imageFailed":
    "Image generation failed. The model selection is unchanged; you can regenerate.",
  "images.error.timeout": "The request timed out.",
  "images.error.identity":
    "The local router identity changed. The operation stopped and the key was not sent on a new connection.",
  "images.error.redial":
    "The trusted connection had to redial, so the operation stopped.",
  "images.error.notReady": "The workbench is not ready.",
  "images.error.storeCorrupt": "Local storage cannot be read.",
  "images.error.storeIncompatible":
    "Local storage needs a newer app before it can be opened.",
  "images.error.failed": "The operation failed.",
  "images.rebuild": "Rebuild empty workbench",
  "images.rebuildDone": "The workbench was rebuilt empty.",
  "images.dropHint": "Drop to import a reference image",
  "images.untitled": "Untitled conversation",
  "images.noConversations": "No conversations yet.",
  "images.starterOverline": "DRAFT ONLY",
  "images.generatedAlt": "Generated image",
  "images.referenceAlt": "Reference image",
  "agents.dsh.homePatchOverride":
    "The dsh home patch already defines llm-pi-ai configuration, so dsh itself refuses profile edits and nothing can be written here.",
  "agents.dsh.scopeNote":
    "Only the selected profiles are rewritten; unselected profiles and other routes stay untouched.",
  "agents.dsh.overlayNote":
    "A dsh launcher overlay (--patch and friends) cannot be checked statically; if it overrides the same entry, dsh itself refuses the write.",
  "agents.wizard.steps": "Agent configuration wizard steps",
  "agents.claudeRank.title": "Claude protocol and capability mapping",
  "agents.claudeWorkspace.primaryTitle": "Primary model & token budget",
  "agents.claudeWorkspace.primaryHint":
    "Default model and inheritance source for Claude roles.",
  "agents.claudeWorkspace.rolesTitle": "Protocol roles & capability mapping",
  "agents.claudeWorkspace.rolesHint":
    "Assign models by capability or adjust each role manually.",
  "agents.claudeWorkspace.agentsLabel": "Agent configuration sections",
  "agents.claudeWorkspace.targets": "Target Agents",
  "agents.claudeWorkspace.selectedModels": "{count} selected models",
  "agents.claudeRank.intro":
    "Roles use supported protocols and capability scores; adjust them below.",
  "agents.claudeRank.details":
    "Model compatibility and scores · {supported}/{total} eligible for Claude",
  "agents.claudeRank.disabled": "Disabled",
  "agents.claudeRank.roleLabel.primary": "Default",
  "agents.claudeRank.roleLabel.opus": "OPUS",
  "agents.claudeRank.roleLabel.sonnet": "SONNET",
  "agents.claudeRank.roleLabel.haiku": "HAIKU",
  "agents.claudeRank.roleLabel.fable": "FABLE",
  "agents.claudeRank.refresh": "Refresh catalog and review again",
  "agents.claudeRank.stale":
    "The catalog changed or could not be verified. Return to editing, refresh the catalog, and review a new preview.",
  "agents.claudeRank.note":
    "Only selected models explicitly supporting Anthropic Messages are eligible. Claude's default may differ from the primary model for other Agents.",
  "agents.claudeRank.fable":
    "FABLE requires Claude Code 2.1.170 or later; disable it if unsupported.",
  "agents.claudeRank.applyAutomatic": "Reassign Claude roles by capability",
  "agents.claudeRank.applyAutomaticNote":
    "Replace Claude's role choices using the selected models' protocols and scores; a disabled FABLE stays disabled. First exclude eligible models with unknown scores and resolve unfinished text drafts.",
  "agents.claudeRank.score": "Capability score: {score}",
  "agents.claudeRank.unknown": "unknown",
  "agents.claudeRank.supported": "Native Anthropic Messages support",
  "agents.claudeRank.converted":
    "Router accepts Anthropic Messages (may translate)",
  "agents.claudeRank.unsupported": "Does not support Anthropic Messages",
  "agents.claudeRank.protocolUnknown":
    "Protocol unknown; unavailable for Claude",
  "agents.claudeRank.noCandidates":
    "No eligible Claude model. For translated models, check that 9router reports accepted input protocols and refresh the catalog. You can also change models or remove Claude to continue.",
  "agents.claudeRank.oldUnavailable":
    "The existing Claude configuration references unavailable models: {models}. Select a new Claude default explicitly and review each role.",
  "agents.claudeRank.exclude": "Exclude {model} from Claude automatic ranking",
  "agents.claudeRank.unhandled":
    "These models support the protocol but have unknown scores: exclude each one or assign it manually to a role.",
  "agents.claudeRank.invalid": "Fix model {model} for role {role}: {reason}.",
  "agents.claudeRank.missing": "not selected",
  "agents.claudeRank.unselected": "not selected in the model step",
  "agents.claudeRank.manual": "manual",
  "agents.claudeRank.auto": "automatic",
  "agents.claudeRank.inherit": "inherits the default",
  "agents.claudeRank.role": "{role}: {model} ({source}, score {score})",
  "agents.capability.derived": "from catalog",
  "agents.capability.manual": "set by hand",
  "agents.capability.unknownShort": "unknown",
  "agents.capability.unknown": "not in catalog; fill in by hand",
  "agents.stage.models": "Pick models",
  "agents.stage.agents": "Pick Agents",
  "agents.wizard.models": "Available models",
  "agents.wizard.catalogTitle": "Router model catalog",
  "agents.wizard.searchPlaceholder": "Filter by model name",
  "agents.wizard.primary": "Primary model",
  "agents.pick.all": "All",
  "agents.pick.chosen": "Selected",
  "agents.pick.unknown": "Unknown protocol",
  "agents.pick.multi": "Multimodal only",
  "agents.pick.visible": "Select all visible models",
  "agents.pick.clear": "Clear selection",
  "agents.pick.empty": "No models match. Reset filters",
  "agents.pick.name": "Model and protocol",
  "agents.pick.caps": "Capabilities and inputs",
  "agents.review.all": "All changes",
  "agents.review.scope": "Writing updates all listed Agents:",
  "agents.wizard.context": "Context",
  "agents.wizard.output": "Max output",
  "agents.wizard.input": "Input modalities",
  "agents.wizard.reasoning": "Reasoning",
  "agents.wizard.protocol": "Protocol",
  "agents.wizard.tools": "Tools",
  "agents.wizard.pickModels": "Pick at least one model to continue.",
  "agents.wizard.applyFor": "Apply the selected models to {agent}",
  "agents.wizard.apply": "Apply the selected models",
  "agents.wizard.applyTo":
    "{count} models will be applied to the selected Agents.",
  "agents.wizard.droppedModels":
    "These models left the catalog and were removed from the selection: {models}",
  "agents.wizard.selectedSummary":
    "Models: {models}; primary: {primary}; targets: {agents}",
  "agents.wizard.noPrimary": "unset",
  "agents.wizard.next": "Next",
  "agents.wizard.pickAgents": "Check at least one Agent to continue.",
  "agents.wizard.selectedAgents": "Selected: {agents}",
  "agents.wizard.back": "Back",
  "agents.catalog.changes": "{count} catalog changes",
  "agents.catalog.title": "Router catalog check",
  "agents.catalog.recheck": "Check again",
  "agents.catalog.checking": "Checking the router catalog…",
  "agents.catalog.unconfirmed":
    "Cannot confirm: the router catalog was not fetched. You can keep editing; the catalog must be verified before writing.",
  "agents.catalog.undeterminable":
    "Cannot determine: no usable catalog baseline yet (it is recorded after the first successful write).",
  "agents.catalog.unchanged": "The router catalog matches the last write.",
  "agents.catalog.drifted": "Capability changes",
  "agents.catalog.adopt": "Adopt router values",
  "agents.catalog.notInDraft": "Not used by the current route",
  "agents.catalog.adoptNote":
    "Adopting requires a new preview and write before it takes effect.",
  "agents.catalog.missing": "Configured but removed by the router",
  "agents.catalog.missingNote":
    "Preview or write fails while the model is unavailable; pick another model.",
  "agents.catalog.added": "Models added by the router",
  "agents.dsh.profiles": "Target profiles",
  "agents.dsh.noProfiles": "No profile can be written.",
  "agents.dsh.profileConfigured": "route present",
  "agents.dsh.profileEmpty": "no route yet",
  "agents.dsh.profileInvalid": "unsupported structure",
  "agents.dsh.profileReadonly": "not writable",
  "agents.dsh.routeKey": "Route key",
  "agents.dsh.ref": "Credential reference",
  "agents.dsh.protocol": "Protocol",
  "agents.dsh.protocolPlaceholder": "Select a protocol",
  "agents.dsh.protocolNote":
    "Protocol stays a manual choice: the catalog cannot derive it yet (9router issue #45).",
  "agents.dsh.routes": "Managed routes (derived from the catalog protocol)",
  "agents.dsh.routesNote":
    "Route keys and protocols are derived from each model's catalog-recommended protocol; nothing to fill in by hand.",
  "agents.dsh.models": "Models",
  "agents.dsh.noModels": "At least one model is required.",
  "agents.dsh.modelName": "Display name",
  "agents.dsh.contextWindow": "Context window",
  "agents.dsh.maxTokens": "Output limit",
  "agents.dsh.input": "Input modalities",
  "agents.dsh.derived": "derived",
  "agents.dsh.overridden": "overridden",
  "agents.dsh.unknown": "not in catalog",
  "agents.dsh.derivedChanged":
    "The catalog capability changed; your manual value is kept.",
  "agents.dsh.removeModel": "Remove",
  "agents.dsh.addModel": "Add model",
  "agents.dsh.addModelPlaceholder": "Pick from the catalog",
  "agents.dsh.error.profiles.required": "Select at least one profile.",
  "agents.dsh.error.profiles.tooMany":
    "More profiles are selected than one managed route allows (11).",
  "agents.dsh.error.profiles.duplicate": "A profile is listed twice.",
  "agents.dsh.error.profiles.unknown":
    "The profile does not exist or is not installed.",
  "agents.dsh.error.profiles.invalid": "The profile name is not usable.",
  "agents.dsh.error.profiles.unwritable":
    "The profile is not writable or has an unsupported structure.",
  "agents.dsh.error.routeKey.required": "The route key is required.",
  "agents.dsh.error.routeKey.invalid":
    "A route key may only contain letters, digits, dots, underscores, and dashes, must start with a letter or digit, and is at most 64 bytes.",
  "agents.dsh.error.routeKey.reserved":
    "The route key collides with an installed pi-ai catalog provider.",
  "agents.dsh.error.ref.required": "The credential reference is required.",
  "agents.dsh.error.ref.invalid":
    "The credential reference must be a POSIX identifier of at most 64 bytes.",
  "agents.dsh.error.api.required": "Select a protocol.",
  "agents.dsh.error.api.unsupported":
    "The installed dsh build does not support that protocol.",
  "agents.dsh.error.models.required": "At least one model is required.",
  "agents.dsh.error.models.tooMany": "Too many models are listed.",
  "agents.dsh.error.models.duplicateId": "A model id is listed twice.",
  "agents.dsh.error.models.invalidId": "The model id is not usable.",
  "agents.dsh.error.models.invalidName":
    "The model display name is not usable.",
  "agents.dsh.error.models.contextWindow":
    "The context window must be a positive integer.",
  "agents.dsh.error.models.maxTokens":
    "The output limit must be a positive integer.",
  "agents.dsh.error.models.input":
    "Pick at least one input modality; duplicates and unsupported modalities are refused.",
  "agents.dsh.error.homePatch.override":
    "The home patch overrides llm-pi-ai, so profiles cannot be written.",
};
