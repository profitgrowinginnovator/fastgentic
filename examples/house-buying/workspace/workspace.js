/* The embedding client binds an authenticated session and validates every action. */
"use strict";
const panel = document.querySelector("#panel");
const status = document.querySelector("#status");
let state;
let pending;
const actions = {
  claim: "Claim review", draft: "Save draft", research: "Request research",
  escalate: "Escalate", release: "Release assignment", submit: "Submit review",
  peer_approve: "Approve reviewed version"
};
function node(tag, text) {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  return element;
}
function render(view) {
  state = view;
  panel.replaceChildren();
  document.querySelector("#case").textContent = view.case_id + " · " + view.phase + " · Revision " + view.revision;
  let notes, enquiries;
  for (const widget of view.catalogue.widgets) {
    const section = node("section");
    if (widget === "comparison") {
      section.append(node("h2", "Document comparison"), node("p", "Original SHA-256 " + view.original));
      if (view.comparison) {
        section.append(node("del", view.comparison.deleted), document.createTextNode(" → "), node("ins", view.comparison.inserted),
          node("p", "Reviewed SHA-256 " + view.comparison.reviewed));
      }
    } else if (widget === "findings") {
      notes = node("textarea");
      notes.id = "findings";
      notes.value = view.findings || "";
      const label = node("label", "Review findings");
      label.htmlFor = notes.id;
      enquiries = node("textarea");
      enquiries.id = "enquiries";
      enquiries.value = (view.outstanding_enquiries || []).join("\n");
      const questions = node("label", "Outstanding enquiries (one per line)");
      questions.htmlFor = enquiries.id;
      section.append(label, notes, questions, enquiries);
    } else if (widget === "actions") {
      for (const action of view.allowed) {
        if (!Object.hasOwn(actions, action)) continue;
        const button = node("button", actions[action]);
        button.onclick = () => {
          if (pending) return;
          pending = Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-");
          for (const control of panel.querySelectorAll("button")) control.disabled = true;
          const body = {op: action};
          if (action === "draft") {
            body.findings = notes.value;
            body.outstanding_enquiries = enquiries.value.split("\n").map(q => q.trim()).filter(Boolean);
          }
          if (action === "submit" || action === "peer_approve") body.reviewed = view.comparison?.reviewed;
          window.parent.postMessage({type:"fastgentic.case.action", id:pending, task:view.task,
            original:view.original, revision:view.revision, action:body}, "*");
        };
        section.append(button);
      }
    }
    panel.append(section);
  }
}
window.addEventListener("message", event => {
  if (event.source !== window.parent || window.parent === window) return;
  const message = event.data;
  if (message?.type === "fastgentic.case.view" && message.view?.catalogue?.id === "case-review@1") {
    if (pending && message.id !== pending) return;
    pending = undefined;
    status.textContent = message.status || "";
    render(message.view);
  }
});
