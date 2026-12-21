// Independent OpenID Provider for the Rust compatibility test only.
import { createServer } from "node:http";
import { Provider } from "oidc-provider";
import { generateKeyPairSync, randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
const { port, secret, life } = JSON.parse(readFileSync(0, "utf8"));
const api = "https://api.example.test";
const key = generateKeyPairSync("rsa", {
  modulusLength: 2048,
}).privateKey.export({ format: "jwk" });
const issuer = new Provider("http://127.0.0.1:" + port, {
  jwks: { keys: [{ ...key, alg: "RS256", use: "sig", kid: randomUUID() }] },
  clients: [
    {
      client_id: "device",
      grant_types: ["urn:ietf:params:oauth:grant-type:device_code"],
      redirect_uris: [],
      response_types: [],
      token_endpoint_auth_method: "none",
    },
    {
      client_id: "worker",
      client_secret: secret,
      grant_types: ["client_credentials"],
      redirect_uris: [],
      response_types: [],
      token_endpoint_auth_method: "client_secret_basic",
    },
  ],
  features: {
    deviceFlow: { enabled: true },
    clientCredentials: { enabled: true },
    resourceIndicators: {
      enabled: true,
      defaultResource: () => api,
      useGrantedResource: () => true,
      getResourceServerInfo: () => ({
        scope: "read",
        audience: api,
        accessTokenFormat: "jwt",
        accessTokenTTL: life,
      }),
    },
  },
  ttl: { ClientCredentials: life },
});
const handle = issuer.callback();
createServer((req, res) => {
  // Synthetic terminal response for the device denial regression check.
  if (req.url === "/test-denied") {
    res.writeHead(400, { "content-type": "application/json" });
    res.end(JSON.stringify({ error: "access_denied" }));
    return;
  }
  handle(req, res);
}).listen(port, "127.0.0.1");
