"use strict";
(async () => {
  const main = document.querySelector("main");
  try {
    const bytes = Uint8Array.from(atob(main.dataset.bundle), c => c.charCodeAt(0));
    delete main.dataset.bundle;
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
    const reader = stream.getReader();
    const decoder = new TextDecoder("utf-8", {fatal: true});
    let code = "", size = 0;
    for (;;) {
      const {done, value} = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > 1024 * 1024) {
        await reader.cancel();
        throw Error("Catalogue size limit exceeded");
      }
      code += decoder.decode(value, {stream:true});
    }
    const script = document.createElement("script");
    script.textContent = code + decoder.decode();
    document.head.append(script);
  } catch {
    main.setAttribute("role", "alert");
    main.textContent = "Could not load the signed workspace.";
  }
})();
