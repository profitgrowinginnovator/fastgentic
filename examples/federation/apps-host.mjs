import { auditedFetch, protocolRecorder } from "../protocol-audit.mjs";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const { build } = sdk("esbuild");
export const mimeType = "text/html;profile=mcp-app";
export function appsClient(url, token) {
  const deadline = AbortSignal.timeout(90000);
  const record = protocolRecorder();
  const transportFetch = record
    ? auditedFetch({ origin: url.origin, protocol: "MCP", record })
    : fetch;
  const transport = new StreamableHTTPClientTransport(url, {
    requestInit: {
      headers: { Authorization: "Bearer " + token },
      redirect: "error",
    },
    fetch: async (input, init) => {
      assert.equal(new URL(input).href, url.href);
      while (!deadline.aborted) {
        try {
          return await transportFetch(input, {
            ...init,
            signal: AbortSignal.any([
              deadline,
              ...(init.signal ? [init.signal] : []),
            ]),
          });
        } catch (error) {
          if (error.cause?.code !== "ECONNREFUSED") throw error;
          await delay(80, undefined, { signal: deadline });
        }
      }
      throw Error("MCP Apps endpoint timed out");
    },
  });
  const client = new Client(
    { name: "independent-browser-host", version: "1" },
    {
      capabilities: {
        extensions: { "io.modelcontextprotocol/ui": { mimeTypes: [mimeType] } },
      },
    },
  );
  return { client, transport };
}
export const js = await build({
  stdin: {
    contents: `
  import {AppBridge,PostMessageTransport} from "@modelcontextprotocol/ext-apps/app-bridge";
  window.attachForm=async function(html,initial){
    const frame=document.querySelector("iframe");
    const bridge=new AppBridge(null,{name:"Independent form host",version:"1"},{serverTools:{}});
    bridge.oncalltool=params=>window.callForm(params);
    bridge.oninitialized=()=>bridge.sendToolResult(initial);
    await bridge.connect(new PostMessageTransport(frame.contentWindow,frame.contentWindow));
    frame.srcdoc=html;
  }`,
    resolveDir: dirname(fileURLToPath(import.meta.url)),
  },
  bundle: true,
  write: false,
  platform: "browser",
  format: "iife",
});
