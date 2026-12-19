import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { IdentityPanel } from "./IdentityPanel";
import { I18nProvider, LANGUAGE_STORAGE_KEY } from "./i18n";
import type { IdentitySummary } from "./ipc";
import { createMockApi } from "./test/api";

const disconnected: IdentitySummary = {
  generation: 0,
  phase: "logged_out",
  account: null,
  access_expires_at: null,
  refresh_expires_at: null,
  verification_uri: null,
  short_code: null,
  remote_revocation_pending: false,
  last_error: null,
};
const connected: IdentitySummary = {
  ...disconnected,
  generation: 1,
  phase: "authenticated",
  account: { user_id: "member", username: "alice", organization_id: "org" },
  access_expires_at: 1900000000,
  refresh_expires_at: 1902592000,
};
const authorization = {
  verification_uri:
    "https://gateway.codeasier.top/auth/native/verify?transaction=public",
  short_code: "ABCD-EFGH",
  browser_opened: true,
};

describe("IdentityPanel", () => {
  it("copies only the pending code on request and handles clipboard denial", async () => {
    const writeText = vi
      .fn()
      .mockRejectedValueOnce(new Error())
      .mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    try {
      const api = createMockApi({
        getIdentityStatus: vi.fn(async () => ({
          ...disconnected,
          ...authorization,
          phase: "login_pending",
        })),
      });
      render(
        <I18nProvider>
          <IdentityPanel api={api} />
        </I18nProvider>,
      );
      const button = await screen.findByRole("button", { name: "复制授权码" });
      expect(writeText).not.toHaveBeenCalled();
      fireEvent.click(button);
      expect(await screen.findByRole("alert")).toHaveTextContent("手动复制");
      fireEvent.click(button);
      expect(await screen.findByText("已复制")).toBeInTheDocument();
      expect(writeText).toHaveBeenLastCalledWith(authorization.short_code);
    } finally {
      vi.unstubAllGlobals();
    }
  });
  it("blocks the app with a modal gate during OAuth and keeps local reset distinct from remote sign-out", async () => {
    let state = disconnected;
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => state),
      connectIdentity: vi.fn(async () => {
        state = {
          ...disconnected,
          generation: 1,
          phase: "login_pending",
          verification_uri: authorization.verification_uri,
          short_code: authorization.short_code,
        };
        return authorization;
      }),
      disconnectIdentity: vi.fn(async () => {
        state = {
          ...disconnected,
          generation: 2,
          phase: "logout_pending",
          remote_revocation_pending: true,
        };
        return state;
      }),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    await waitFor(() => expect(api.getIdentityStatus).toHaveBeenCalled());
    expect(
      screen.getByRole("dialog", { name: "GitCode 身份认证" }),
    ).toHaveAttribute("aria-modal", "true");
    fireEvent.click(
      await screen.findByRole("button", { name: "连接 GitCode 账号" }),
    );
    expect(await screen.findByText("ABCD-EFGH")).toBeInTheDocument();
    expect(
      screen.getByText(authorization.verification_uri),
    ).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: "取消登录" }));
    expect(await screen.findByText(/远端退出待确认/)).toBeInTheDocument();
    expect(screen.queryByText("已撤销")).not.toBeInTheDocument();
    expect(api.getCredential).not.toHaveBeenCalled();
    expect(api.deleteCredential).not.toHaveBeenCalled();
  });
  it("reports a concrete authentication-service failure instead of waiting for a browser", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => ({
        ...disconnected,
        last_error: "AUTH_UNAVAILABLE",
      })),
      connectIdentity: vi.fn(),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      /认证服务不可用/,
    );
    expect(screen.getByRole("alert")).toHaveTextContent(/AUTH_UNAVAILABLE/);
    expect(screen.queryByText(/等待浏览器授权/)).not.toBeInTheDocument();
  });
  it("distinguishes a missing organization membership from a network failure", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => ({
        ...disconnected,
        phase: "authorizing",
        last_error: "ORG_MEMBERSHIP_REQUIRED",
      })),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(
      /不是指定组织成员/,
    );
    expect(screen.queryByText(/检查网络/)).not.toBeInTheDocument();
  });
  it("asks for a network check only when the authentication service cannot be reached", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => ({
        ...disconnected,
        last_error: "IDENTITY_NETWORK_UNAVAILABLE",
      })),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(/请检查网络/);
  });
  it("tells the user which GitCode scopes a new authorization needs", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => ({
        ...disconnected,
        last_error: "CERT_REAUTH_REQUIRED",
      })),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(await screen.findByRole("alert")).toHaveTextContent(/all_user/);
    expect(screen.getByRole("alert")).toHaveTextContent(/read_groups/);
  });
  it("hides the modal gate once authenticated and ignores late stale status responses", async () => {
    let resolveOld!: (value: IdentitySummary) => void;
    const old = new Promise<IdentitySummary>((resolve) => {
      resolveOld = resolve;
    });
    const api = createMockApi({
      getIdentityStatus: vi
        .fn()
        .mockImplementationOnce(() => old)
        .mockResolvedValue(connected),
      connectIdentity: vi.fn().mockResolvedValue(authorization),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "连接 GitCode 账号" }),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("dialog", { name: "GitCode 身份认证" }),
      ).not.toBeInTheDocument(),
    );
    await act(async () => resolveOld(disconnected));
    expect(
      screen.queryByRole("dialog", { name: "GitCode 身份认证" }),
    ).not.toBeInTheDocument();
  });

  it.each([
    [
      "zh-CN",
      "membership_required",
      "ORG_MEMBERSHIP_REQUIRED",
      "不是指定组织成员",
    ],
    ["en", "membership_required", "ORG_MEMBERSHIP_REQUIRED", "not a member"],
    ["zh-CN", "needs_login", "AUTH_LOGIN_DENIED", "拒绝本次登录"],
    ["en", "needs_login", "AUTH_LOGIN_DENIED", "denied in the browser"],
    ["zh-CN", "needs_login", "ROUTER_SESSION_EXPIRED", "重新登录"],
    ["en", "needs_login", "ROUTER_SESSION_EXPIRED", "Sign in again"],
    ["zh-CN", "needs_login", "AUTH_CLOCK_SKEW", "同步系统时间后重新登录"],
    ["en", "needs_login", "AUTH_CLOCK_SKEW", "system clock"],
    ["zh-CN", "unavailable", "AUTH_UNAVAILABLE", "稍后重试"],
    ["en", "unavailable", "AUTH_UNAVAILABLE", "retry later"],
  ])(
    "renders %s %s without changing model credentials",
    async (language, phase, last_error, text) => {
      localStorage.setItem(LANGUAGE_STORAGE_KEY, language);
      const api = createMockApi({
        getIdentityStatus: vi.fn(async () => ({
          ...disconnected,
          phase,
          last_error,
        })),
      });
      render(
        <I18nProvider>
          <IdentityPanel api={api} />
        </I18nProvider>,
      );
      expect(await screen.findByRole("alert")).toHaveTextContent(text);
      expect(api.deleteCredential).not.toHaveBeenCalled();
    },
  );

  it("restores a pending browser confirmation after a WebView reload", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => ({
        ...disconnected,
        phase: "login_pending",
        verification_uri: authorization.verification_uri,
        short_code: authorization.short_code,
      })),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(
      await screen.findByText(authorization.short_code),
    ).toBeInTheDocument();
    expect(api.connectIdentity).toBeUndefined();
  });

  it("renders inline inside settings without a modal backdrop and keeps the account visible", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => connected),
      disconnectIdentity: vi.fn(async () => disconnected),
    });
    const { container } = render(
      <I18nProvider>
        <IdentityPanel api={api} inline />
      </I18nProvider>,
    );
    expect(await screen.findByText(/alice/)).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(
      screen.getByRole("region", { name: "GitCode 身份认证" }),
    ).toBeInTheDocument();
    expect(container.querySelector(".identity-inline")).not.toBeNull();
    expect(
      screen.queryByRole("button", { name: "更新与诊断" }),
    ).not.toBeInTheDocument();
  });

  it("shows the inline panel while logged out without blocking the page", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => disconnected),
    });
    const { container } = render(
      <I18nProvider>
        <IdentityPanel api={api} inline />
      </I18nProvider>,
    );
    await screen.findByRole("region", { name: "GitCode 身份认证" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(container.querySelector(".dialog-backdrop")).toBeNull();
    expect(
      screen.getByRole("button", { name: "连接 GitCode 账号" }),
    ).toBeInTheDocument();
  });

  it("keeps maintenance reachable and offers account logout outside the modal", async () => {
    const onMaintenance = vi.fn();
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => connected),
      disconnectIdentity: vi.fn(async () => disconnected),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} maintenance onMaintenance={onMaintenance} />
      </I18nProvider>,
    );
    expect(await screen.findByText(/alice/)).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "退出 GitCode 登录" }));
    await waitFor(() => expect(api.disconnectIdentity).toHaveBeenCalledOnce());
    expect(api.deleteCredential).not.toHaveBeenCalled();
  });

  it("does not hide maintenance when the session store cannot be read", async () => {
    const onMaintenance = vi.fn();
    const api = createMockApi({
      getIdentityStatus: vi
        .fn()
        .mockRejectedValue({ code: "AUTH_STATE_INVALID" }),
    });
    render(
      <I18nProvider>
        <IdentityPanel api={api} onMaintenance={onMaintenance} />
      </I18nProvider>,
    );
    await screen.findByRole("alert");
    fireEvent.click(screen.getByRole("button", { name: "更新与诊断" }));
    expect(onMaintenance).toHaveBeenCalledOnce();
  });

  it("yields the modal to the existing Agent leave confirmation and restores it on cancel", async () => {
    const api = createMockApi({
      getIdentityStatus: vi.fn(async () => disconnected),
    });
    const { rerender } = render(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    await screen.findByRole("dialog", { name: "GitCode 身份认证" });
    rerender(
      <I18nProvider>
        <IdentityPanel api={api} confirmationPending />
      </I18nProvider>,
    );
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    rerender(
      <I18nProvider>
        <IdentityPanel api={api} />
      </I18nProvider>,
    );
    expect(
      screen.getByRole("dialog", { name: "GitCode 身份认证" }),
    ).toBeInTheDocument();
    expect(api.deleteCredential).not.toHaveBeenCalled();
  });
});
