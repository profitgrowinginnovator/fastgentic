"use strict";
const el = id => document.getElementById(id);
let state, busy = false, readingActivity = false;
function add(parent, tag, text) {
  const child = document.createElement(tag);
  child.textContent = text;
  parent.appendChild(child);
  return child;
}
function list(id, values) {
  el(id).replaceChildren();
  for (const text of values) add(el(id), "li", text);
}
function render(next) {
  state = next;
  el("open").hidden = el("request").hidden = !!state.case && state.execution.status !== "completed";
  el("workspace").hidden = el("developer").hidden = !state.case;
  if (!state.case) return;
  const record = state.case;
  el("reply").textContent = record.explanation;
  el("policy").textContent = record.policy.text || "";
  list("offers", record.offers.map(o => o.mode + " · Amsterdam " + o.departure + " → London " + o.arrival + " · £" + o.fare_gbp));
  list("history", record.history);
  const pairs = [["Case",record.case_id],["Execution",state.task],["Original flight",record.original_flight],
    ["Traveller request",record.preference],["Decision",record.status],["Selection",record.choice],["Reservation",record.reference]];
  el("record").replaceChildren();
  for (const [name, value] of pairs) if (value) {
    add(el("record"), "dt", name);
    add(el("record"), "dd", value);
  }
  el("task").textContent = state.execution.subscription || state.execution.status;
  el("actions").replaceChildren();
  const task = state.definition.steps.find(s => s.op === "human_choice" && s.subscription === state.execution.subscription);
  if (task && state.execution.status === "waiting") for (const choice of task.choices) {
    const b = add(el("actions"), "button", choice);
    b.onclick = () => load("/api/respond", {task:state.task,revision:state.execution.revision,
      subscription:task.subscription,choice,role:el("role").value});
  }
  const effects = state.effects || [];
  el("effects").replaceChildren();
  for (const effect of effects) {
    const item = add(el("effects"), "li", "");
    const panel = add(item, "details", "");
    add(panel, "summary", effect.target + " · " + effect.id.split(":").pop() + " · " + effect.state);
    add(panel, "pre", JSON.stringify(effect, null, 2));
  }
  el("flow").replaceChildren();
  state.definition.steps.forEach((step, index) => {
    const matches = effects.filter(e => e.id.split(":")[1]?.split(".")[0] === String(index));
    const panel = add(el("flow"), "details", "");
    const waiting = step.subscription && step.subscription === state.execution.subscription;
    add(panel, "summary", (index+1) + ". " + (step.target || step.subscription || step.op) +
      (waiting ? " · waiting for response" : matches.length ? " · " + matches.map(m => m.state).join(", ") : ""));
    add(panel, "pre", JSON.stringify({step, effects:matches}, null, 2));
  });
  list("events", state.events.map(e => e.revision + " · " + e.kind + " · " + e.id));
  el("definition").textContent = "Application SHA-256 " + state.digest + "\n" + JSON.stringify(state.definition, null, 2);
}
async function load(path, data) {
  if (busy) return;
  busy = true;
  if (path === "/api/open") el("activity").hidden = true;
  document.querySelectorAll("button").forEach(b => b.disabled = true);
  el("status").textContent = "Contacting the signed worker…";
  try {
    const response = await fetch(path, data ? {method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(data)} : {});
    const next = await response.json();
    if (!response.ok) throw new Error(next.error || "Unable to load case");
    render(next);
    el("status").textContent = next.case ? next.protocol + " · revision " + next.execution.revision : "Ready to open a local case.";
  } catch (e) {
    el("status").textContent = e.message + " Previously displayed data may be stale.";
  } finally {
    busy = false;
    document.querySelectorAll("button").forEach(b => b.disabled = false);
  }
}
el("refresh").onclick = () => load("/api/case");
el("open").onclick = () => load("/api/open", {message:el("message").value,preset:el("preset").value});
load("/api/case");

const defaultMessage = el("message").value;
el("preset").onchange = () => {
  el("message").value = el("preset").value === "specialist" ? "My flight from Amsterdam to London was cancelled. I can only depart after 22:00." : defaultMessage;
};
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && state?.execution?.status === "waiting") load("/api/case");
});

let checkingRevision = false;
setInterval(async () => {
  if (busy || checkingRevision || document.hidden || state?.execution?.status !== "waiting") return;
  checkingRevision = true;
  try {
    const response = await fetch("/api/revision");
    if (!response.ok) throw new Error();
    const remote = await response.json();
    if (!busy && (remote.task !== state.task || remote.revision !== state.execution.revision)) await load("/api/case");
  } catch {
    if (!busy) el("status").textContent = "Disconnected. Refresh to reload the authoritative case.";
  } finally {
    checkingRevision = false;
  }
}, 45000);

setInterval(async () => {
  if (!busy || readingActivity || document.hidden) return;
  readingActivity = true;
  try {
    const response = await fetch("/api/activity");
    if (!response.ok || !busy) return;
    const {transitions} = await response.json();
    if (!busy || !transitions?.length) return;
    const last = transitions.at(-1);
    el("activity").hidden = false;
    list("transitions", transitions.map(t => "Revision " + t.revision + " · " + t.status +
      (t.subscription ? " · " + t.subscription : "")));
    el("status").textContent = "Worker " + last.status + " · revision " + last.revision;
  } catch {
    // The main request reports a disconnected backend and preserves the previous snapshot.
  } finally {
    readingActivity = false;
  }
}, 2000);
