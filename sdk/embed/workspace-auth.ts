import { beginLogin } from "@fastgentic/client/oidc";

type PublicClient = Omit<Parameters<typeof beginLogin>[0], "callback">;
export type WorkspaceAccess =
  { mode: "local" } | ({ mode: "oidc" } & PublicClient);
export type LoginSession = Awaited<
  ReturnType<Awaited<ReturnType<typeof beginLogin>>["finish"]>
>;

export function receiveCallback() {
  const url = new URL(window.location.href);
  if (!url.searchParams.has("code") && !url.searchParams.has("error"))
    return false;
  history.replaceState(null, "", url.pathname);
  if (window.opener && url.protocol === "https:" && url.pathname === "/") {
    window.opener.postMessage(
      { type: "fastgentic.login", url: url.href },
      url.origin,
    );
  }
  return true;
}

// Navigation is the workspace's responsibility. The SDK owns the OIDC exchange.
export async function signIn(config: PublicClient): Promise<LoginSession> {
  if (location.protocol !== "https:") throw Error("HTTPS required");
  const popup = window.open(
    "about:blank",
    "_blank",
    "popup,width=520,height=740",
  );
  if (!popup) throw Error("Sign-in window unavailable");
  try {
    const pending = await beginLogin({
      ...config,
      callback: location.origin + "/",
    });
    if (popup.closed) throw Error("Sign-in cancelled");
    const url = await new Promise<URL>((resolve, reject) => {
      const deadline = Date.now() + 300_000;
      function receive(event: MessageEvent) {
        if (
          event.origin !== location.origin ||
          event.source !== popup ||
          event.data?.type !== "fastgentic.login" ||
          typeof event.data.url !== "string"
        )
          return;
        try {
          resolve(new URL(event.data.url));
        } catch {
          reject(Error("Invalid callback"));
        }
        cleanup();
      }
      function cleanup() {
        clearInterval(timer);
        window.removeEventListener("message", receive);
      }
      const timer = setInterval(() => {
        if (popup.closed || Date.now() >= deadline) {
          cleanup();
          reject(Error("Sign-in cancelled or expired"));
        }
      }, 400);
      window.addEventListener("message", receive);
      try {
        popup.location.replace(pending.authorization.href);
      } catch (error) {
        cleanup();
        reject(error);
      }
    });
    return await pending.finish(url);
  } finally {
    popup.close();
  }
}
