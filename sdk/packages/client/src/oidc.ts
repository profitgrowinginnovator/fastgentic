/** Redirect navigation belongs to the host. Keep this handle in memory in the opener. */
import * as oauth from "oauth4webapi";
type Settings = {
  issuer: string;
  clientId: string;
  callback: string;
  scopes?: string[];
};
function checked(value: string) {
  const url = new URL(value);
  if (
    url.protocol !== "https:" ||
    url.username ||
    url.password ||
    url.hash ||
    url.search
  )
    throw Error("Expected an HTTPS endpoint");
  return url;
}
const options = () => ({ signal: AbortSignal.timeout(10000) });
export async function beginLogin(settings: Settings) {
  const issuer = checked(settings.issuer),
    redirect = checked(settings.callback);
  const client: oauth.Client = { client_id: settings.clientId };
  const server = await oauth.processDiscoveryResponse(
    issuer,
    await oauth.discoveryRequest(issuer, options()),
  );
  for (const value of [
    server.authorization_endpoint,
    server.token_endpoint,
    server.jwks_uri,
    server.revocation_endpoint,
  ]) {
    if (value !== undefined && checked(value).origin !== issuer.origin)
      throw Error("Unexpected identity endpoint");
  }
  if (
    !server.authorization_endpoint ||
    !server.token_endpoint ||
    !server.jwks_uri
  )
    throw Error("Incomplete issuer metadata");
  const authorization = new URL(server.authorization_endpoint);
  const state = oauth.generateRandomState(),
    nonce = oauth.generateRandomNonce(),
    verifier = oauth.generateRandomCodeVerifier();
  authorization.search = new URLSearchParams({
    client_id: client.client_id,
    response_type: "code",
    redirect_uri: redirect.href,
    scope: [...new Set(["openid", ...(settings.scopes ?? [])])].join(" "),
    state,
    nonce,
    code_challenge_method: "S256",
    code_challenge: await oauth.calculatePKCECodeChallenge(verifier),
  }).toString();
  const deadline = Date.now() + 300000;
  let used = false;
  return {
    authorization,
    async finish(callback: URL) {
      if (used || Date.now() >= deadline) throw Error("Login expired");
      used = true;
      if (
        callback.origin !== redirect.origin ||
        callback.pathname !== redirect.pathname ||
        callback.hash ||
        callback.username ||
        callback.password
      )
        throw Error("Unexpected callback");
      const params = oauth.validateAuthResponse(
        server,
        client,
        callback,
        state,
      );
      const response = await oauth.authorizationCodeGrantRequest(
        server,
        client,
        oauth.None(),
        params,
        redirect.href,
        verifier,
        options(),
      );
      const tokens = await oauth.processAuthorizationCodeResponse(
        server,
        client,
        response,
        { requireIdToken: true, expectedNonce: nonce },
      );
      await oauth.validateApplicationLevelSignature(
        server,
        response,
        options(),
      );
      return session(server, client, tokens);
    },
  };
}
function session(
  server: oauth.AuthorizationServer,
  client: oauth.Client,
  initial: oauth.TokenEndpointResponse,
) {
  let current: oauth.TokenEndpointResponse | undefined;
  let expiry = 0,
    closed = false,
    pending: Promise<void> | undefined;
  const subject = oauth.getValidatedIdTokenClaims(initial)?.sub;
  if (!subject) throw Error("Missing OIDC subject");
  function save(next: oauth.TokenEndpointResponse) {
    if (
      next.token_type !== "bearer" ||
      !next.expires_in ||
      next.expires_in <= 0 ||
      next.expires_in > 86400 ||
      next.access_token.length > 8192
    )
      throw Error("Invalid session");
    expiry = Date.now() + next.expires_in * 1000;
    current = next;
  }
  save(initial);
  async function refresh() {
    const old = current?.refresh_token;
    current = undefined;
    if (!old) throw Error("Sign in again");
    const response = await oauth.refreshTokenGrantRequest(
      server,
      client,
      oauth.None(),
      old,
      options(),
    );
    const next = await oauth.processRefreshTokenResponse(
      server,
      client,
      response,
    );
    if (next.id_token) {
      await oauth.validateApplicationLevelSignature(
        server,
        response,
        options(),
      );
      if (oauth.getValidatedIdTokenClaims(next)?.sub !== subject)
        throw Error("Subject changed");
    }
    save({ ...next, refresh_token: next.refresh_token ?? old });
  }
  return {
    async getAccessToken() {
      if (closed) throw Error("Signed out");
      if (pending || Date.now() >= expiry - 5000) {
        pending ??= refresh().finally(() => {
          pending = undefined;
        });
        await pending;
      }
      if (closed || !current || Date.now() >= expiry)
        throw Error("Session expired");
      return current.access_token;
    },
    async logout() {
      closed = true;
      await pending?.catch(() => {});
      const tokens = current;
      current = undefined;
      if (!tokens || !server.revocation_endpoint) return false;
      const results = await Promise.allSettled(
        [tokens.refresh_token, tokens.access_token]
          .filter((x): x is string => !!x)
          .map(async (token) => {
            const response = await oauth.revocationRequest(
              server,
              client,
              oauth.None(),
              token,
              options(),
            );
            await oauth.processRevocationResponse(response);
          }),
      );
      return results.every((r) => r.status === "fulfilled");
    },
  };
}
