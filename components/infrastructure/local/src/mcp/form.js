"use strict";
const config = JSON.parse(new TextDecoder().decode(Uint8Array.from(
  document.querySelector("main").dataset.form.match(/../g), byte => parseInt(byte, 16))));
const form = document.querySelector("form");
const box = form.querySelector("input");
const button = form.querySelector("button");
const output = form.querySelector("output");
document.querySelector("h1").textContent = config.form.title;
document.querySelector("label span").textContent = config.form.field.label;
button.textContent = config.form.action.label;
let serial = 1;
let revision;
let session;
let pending;
const send = msg => parent.postMessage({jsonrpc:"2.0", ...msg}, "*");
function show(result) {
  output.textContent = result.content?.find(item => item.type === "text")?.text || "";
  if (Number.isSafeInteger(result._meta?.revision)) {
    revision = result._meta.revision;
    session = result._meta.session;
    button.disabled = !session;
  }
}
window.addEventListener("message", event => {
  if (event.source !== parent || event.data?.jsonrpc !== "2.0") return;
  const msg = event.data;
  if (msg.id === 1 && msg.result?.protocolVersion === "2026-01-26") {
    send({method:"ui/notifications/initialized"});
  } else if (msg.method === "ui/notifications/tool-result") {
    show(msg.params);
  } else if (msg.id === pending && pending !== undefined) {
    pending = undefined;
    if (msg.result) show(msg.result);
    else output.textContent = "Refresh the invoice check before trying again.";
  }
});
button.addEventListener("click", () => {
  if (!session || pending !== undefined) return;
  pending = ++serial;
  button.disabled = true;
  send({id:pending,method:"tools/call",params:{name:config.name,
    arguments:{[config.form.field.name]:box.checked},_meta:{"fastgentic/action":{session, revision}}}});
});
send({id:1,method:"ui/initialize",params:{protocolVersion:"2026-01-26",
  appInfo:{name:"Fastgentic invoice form",version:"1"},appCapabilities:{}}});
