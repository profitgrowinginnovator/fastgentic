"use strict";
const config = JSON.parse(new TextDecoder().decode(Uint8Array.from(
  document.querySelector("main").dataset.view.match(/../g), byte => parseInt(byte, 16))));
document.querySelector("h1").textContent = config.title;
const output = document.querySelector("p");
const send = msg => parent.postMessage({jsonrpc:"2.0", ...msg}, "*");
function show(result) {
  const value = result?.structuredContent?.[config.field];
  const snapshot = typeof value === "string" && Object.hasOwn(config.states, value) ? config.states[value] : null;
  // Read only the catalogue's accessible text. Never attach signed markup or server data as HTML.
  const p = typeof snapshot === "string" && !snapshot.includes("<!") &&
    new DOMParser().parseFromString(snapshot,"application/xml").documentElement;
  const valid = p && p.localName === "p" && p.childElementCount === 0 &&
    p.getAttribute("role") === "status" && p.getAttribute("aria-label") === config.title;
  output.setAttribute("role", valid ? "status" : "alert");
  output.setAttribute("aria-label",config.title);
  output.textContent = valid ? p.textContent : "Unknown status.";
}
window.addEventListener("message", event => {
  if(event.source !== parent || event.data?.jsonrpc !== "2.0") return;
  const msg=event.data;
  if(msg.id === 1 && msg.result?.protocolVersion === "2026-01-26") send({method:"ui/notifications/initialized"});
  else if(msg.method === "ui/notifications/tool-result") show(msg.params);
});
send({id:1,method:"ui/initialize",params:{protocolVersion:"2026-01-26",
 appInfo:{name:"Fastgentic status",version:"1"},appCapabilities:{}}});
