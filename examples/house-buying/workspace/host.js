/* Embed in an authenticated case client. readView and execute run with the caller's session. */
export async function mountCase(container, catalogue, assets, readView, execute) {
  if (catalogue.id !== "case-review@1") throw new Error("Unsupported case catalogue");
  for (const name of ["index.html", "workspace.js"]) {
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(assets[name])));
    if (Array.from(hash, x => x.toString(16).padStart(2, "0")).join("") !== catalogue.resources[name])
      throw new Error("Case resource digest differs from the signed definition");
  }
  const script = assets["workspace.js"];
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(script)));
  const policy = "default-src 'none'; script-src 'sha256-" + btoa(String.fromCharCode(...hash)) +
    "'; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'";
  const frame = document.createElement("iframe");
  frame.title = "Contract review";
  frame.sandbox = "allow-scripts";
  frame.style.cssText = "width:100%;height:90vh;border:0";
  const view = await readView();
  let current = view;
  let busy = false;
  function publish(id,status) {
    frame.contentWindow.postMessage({type:"fastgentic.case.view",id,status,
      view:{...current,catalogue}}, "*");
  }
  async function handle(event) {
    const msg = event.data;
    if (event.source !== frame.contentWindow || event.origin !== "null" ||
        msg?.type !== "fastgentic.case.action" || typeof msg.id !== "string" || busy) return;
    busy = true;
    try {
      current = await readView();
      if (msg.task !== current.task || msg.original !== current.original ||
          msg.revision !== current.revision || !current.allowed.includes(msg.action?.op))
        throw new Error("Assignment changed. Refresh the case.");
      await execute({task:current.task,original:current.original,revision:current.revision,action:msg.action});
      current = await readView();
      publish(msg.id,"Action recorded.");
    } catch {
      // A revoked session must clear the prior document and findings.
      try {current = await readView();publish(msg.id,"Action declined. Check the current assignment.");}
      catch {frame.remove();window.removeEventListener("message",handle);}
    } finally {busy=false;}
  }
  frame.onload = () => publish(undefined,"");
  window.addEventListener("message",handle);
  frame.srcdoc = assets["index.html"].replace("<title>",'<meta http-equiv="Content-Security-Policy" content="'+policy+'"><title>')
    .replace('<script src="workspace.js"></script>',()=>"<script>"+script+"</script>");
  container.replaceChildren(frame);
  return () => {window.removeEventListener("message",handle);frame.remove();};
}
