import { readFile, writeFile, mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { actionSectionSchema, updateSignedPresentation } from "@fastgentic/react";

if (process.argv.length !== 4 && !(process.argv.length === 6 && process.argv[4] === "--oidc"))
  throw Error("Usage: build-workspace.mjs workspace.json output-directory [--oidc public-client.json]");
// This public client configuration belongs to the deployment, outside the app bindings.
let auth = { mode: "local" };
if (process.argv[4] === "--oidc") {
  const cfg = JSON.parse(await readFile(process.argv[5], "utf8"));
  const issuer = new URL(cfg.issuer);
  if (Object.keys(cfg).some(k => !["issuer", "clientId", "scopes"].includes(k)) ||
      typeof cfg.issuer !== "string" || issuer.protocol !== "https:" ||
      issuer.username || issuer.password || issuer.search || issuer.hash ||
      typeof cfg.clientId !== "string" || !/^[!-~]{1,160}$/.test(cfg.clientId) ||
      (cfg.scopes !== undefined && (!Array.isArray(cfg.scopes) || cfg.scopes.length > 16 ||
        cfg.scopes.some(s => typeof s !== "string" || !/^[\x21\x23-\x5B\x5D-\x7E]{1,128}$/.test(s)))))
    throw Error("Invalid public OIDC settings");
  auth = { mode: "oidc", ...cfg };
}
const deployment = JSON.stringify(auth).replaceAll("<", "\\u003c");
const logo = await readFile(new URL("./fastgentic.png", import.meta.url), "base64");
const config = JSON.parse(await readFile(process.argv[2], "utf8"));
if (config.schedules !== undefined && typeof config.schedules !== "boolean")
  throw Error("Invalid schedule visibility");
if (
  config.workQueues !== undefined &&
  (!Array.isArray(config.workQueues) ||
    !config.workQueues.length ||
    config.workQueues.length > 8 ||
    new Set(config.workQueues).size !== config.workQueues.length ||
    config.workQueues.some(
      (q) => typeof q !== "string" || (!(config.workQueues.length === 1 && q === "@authorized") && !/^[A-Za-z0-9_]{1,80}$/.test(q)),
    ))
)
  throw Error("Invalid work queues");
const key = /^[a-z][a-z0-9_]{0,63}$/;
if (config.assignedInbox !== undefined) {
  // Public, synthetic fixtures only. The gateway authorises every offer and decision.
  const inbox = config.assignedInbox;
  const elements = updateSignedPresentation(inbox?.list)?.elements;
  const rows = elements?.[inbox?.table]?.props?.rows;
  if (auth.mode !== "local" || !inbox || !key.test(inbox.actor ?? "") ||
      typeof inbox.title !== "string" || !inbox.title.trim() || inbox.title.length > 100 ||
      typeof inbox.prefix !== "string" || inbox.prefix.length > 8 ||
      !updateSignedPresentation(inbox.detail) || inbox.detail.elements[inbox.detail.root].type !== "Card" ||
      elements?.[inbox.table]?.type !== "RecordTable" || elements?.[inbox.count]?.type !== "KPI" ||
      elements?.[inbox.sum]?.type !== "KPI" || inbox.sum === inbox.count ||
      !Array.isArray(inbox.items) || !inbox.items.length || inbox.items.length > 24 ||
      inbox.items.length !== rows.length ||
      (inbox.discovery !== undefined && (!inbox.discovery ||
        !key.test(inbox.discovery.route ?? "") || !key.test(inbox.discovery.subscription ?? "") ||
        Object.keys(inbox.discovery).length !== 2)) ||
      inbox.items.some((item, index) => !item || item.id !== rows[index].id ||
        (inbox.discovery ? Object.hasOwn(item,"execution") : !/^gateway-[a-f0-9]{64}$/.test(item.execution)) ||
        !Number.isSafeInteger(item.amount) || item.amount < 0 || item.amount > 1000000000) ||
      (!inbox.discovery && new Set(inbox.items.map(i => i.execution)).size !== inbox.items.length) ||
      new Set(inbox.items.map(i => i.id)).size !== inbox.items.length)
    throw Error("Invalid assignment directory");
}
for (const field of [
  config.list?.application,
  config.list?.capability,
  config.list?.key,
  config.list?.label,
  config.list?.status,
  config.detail?.application,
  config.detail?.capability,
  config.detail?.input,
])
  if (typeof field !== "string" || !key.test(field))
    throw Error("Invalid workspace binding");
if (
  typeof config.name !== "string" ||
  !config.name.trim() ||
  config.name.length > 100
)
  throw Error("Invalid workspace name");
if (
  config.documents !== undefined &&
  [
    config.documents?.application,
    config.documents?.capability,
    config.documents?.document?.application,
    config.documents?.document?.capability,
    config.documents?.document?.source,
  ].some((value) => typeof value !== "string" || !key.test(value))
)
  throw Error("Invalid document workspace binding");
if (
  config.detail.submissionRequestOutput !== undefined &&
  (typeof config.detail.submissionRequestOutput !== "string" ||
    !key.test(config.detail.submissionRequestOutput))
) {
  throw Error("Invalid submission request binding");
}
if (
  config.detail.timeline !== undefined &&
  [config.detail.timeline.source, config.detail.timeline.output].some(
    (value) => typeof value !== "string" || !key.test(value),
  )
) {
  throw Error("Invalid timeline workspace binding");
}
if (
  config.entry !== undefined &&
  [
    config.entry?.application,
    config.entry?.capability,
    config.entry?.layout,
    config.entry?.title,
  ].some((value) => typeof value !== "string" || !key.test(value))
)
  throw Error("Invalid workspace entry binding");
if (
  config.documents?.document?.delivery !== undefined &&
  [
    config.documents.document.delivery?.pageCountOutput,
    config.documents.document.delivery?.formatInput,
    config.documents.document.delivery?.pageInput,
  ].some((value) => typeof value !== "string" || !key.test(value))
) {
  throw Error("Invalid artifact delivery binding");
}
if (
  config.documents?.document?.review !== undefined &&
  [
    config.documents.document.review?.application,
    config.documents.document.review?.capability,
    config.documents.document.review?.availableOutput,
  ].some((value) => typeof value !== "string" || !key.test(value))
) {
  throw Error("Invalid document review binding");
}
const tasks = config.documents?.document?.tasks;
if (
  tasks !== undefined &&
  (!Array.isArray(tasks) ||
    tasks.length > 8 ||
    tasks.some(
      (task) =>
        [task?.application, task?.capability, task?.availableOutput].some(
          (field) => typeof field !== "string" || !key.test(field),
        ) ||
        typeof task?.label !== "string" ||
        !task.label.trim() ||
        task.label.length > 80,
    ) ||
    new Set(tasks.map((task) => task.capability)).size !== tasks.length)
)
  throw Error("Invalid document task bindings");
const doc = config.documents?.document;
if (doc?.taskPlacement !== undefined) {
  const fields = [doc.parentInput, doc.keyInput, doc.revisionInput];
  if (doc.taskPlacement !== "case" || !config.detail.afterSummary ||
      !tasks?.length || doc.review !== undefined ||
      new Set(fields).size !== fields.length ||
      [...fields, config.documents.parentInput, config.documents.cursorInput,
        config.documents.rowsOutput, config.documents.cursorOutput].some(
        (field) => typeof field !== "string" || !key.test(field)) ||
      config.documents.parentInput === config.documents.cursorInput ||
      config.documents.rowsOutput === config.documents.cursorOutput)
    throw Error("Invalid case document task bindings");
}
const detailTasks =
  config.detail.tasks ??
  (config.detail.task === undefined ? [] : [config.detail.task]);
const boundRows = Array.isArray(detailTasks)
  ? detailTasks.filter((task) => task?.rowId !== undefined).map((task) => task.rowId)
  : undefined;
if (
  (config.detail.recordPageSize !== undefined &&
    (!Number.isInteger(config.detail.recordPageSize) ||
      config.detail.recordPageSize < 2 || config.detail.recordPageSize > 100)) ||
  (config.detail.composer !== undefined && typeof config.detail.composer !== "boolean") ||
  !boundRows || new Set(boundRows).size !== boundRows.length ||
  boundRows.some((row) => typeof row !== "string" || !key.test(row)) ||
  (config.detail.tasks !== undefined &&
    (!Array.isArray(config.detail.tasks) ||
      config.detail.task !== undefined)) ||
  detailTasks.length > 12 ||
  detailTasks.some(
    (task) =>
      (task?.rowId !== undefined &&
        (task.rowId !== task.inputOutput || task.rowId !== task.capability)) ||
      ((task?.waitingLabel !== undefined || task?.waitingSubscription !== undefined) &&
        (!task.restoreAssignment || typeof task.waitingSubscription !== "string" ||
          !key.test(task.waitingSubscription) || typeof task.waitingLabel !== "string" ||
          !task.waitingLabel.trim() || task.waitingLabel.length > 120)) ||
      (task?.restoreAssignment !== undefined &&
        (typeof task.restoreAssignment !== "boolean" || !task.inlineActions || !task.rowId || !task.badge)) ||
      (task?.stages !== undefined &&
        (!task.inlineActions || !task.badge || !task.stages || typeof task.stages !== "object" ||
          Array.isArray(task.stages) || Object.keys(task.stages).length > 32 ||
          Object.entries(task.stages).some(([action, stage]) =>
            !key.test(action) || typeof stage?.title !== "string" ||
            !stage.title.trim() || stage.title.length > 80 || typeof stage.detail !== "string" ||
            !stage.detail.trim() || stage.detail.length > 512))) ||
      (task?.badge !== undefined &&
        (!task.rowId || !Number.isInteger(task.badge?.column) ||
          task.badge.column < 1 || task.badge.column > 15 ||
          typeof task.badge.value !== "string" || task.badge.value.length > 120 ||
          !["success","warning","neutral","danger"].includes(task.badge.tone))) ||
      (task?.inlineActions !== undefined &&
        (typeof task.inlineActions !== "boolean" || !task.rowId || task.review || task.messageInput)) ||
      (task?.review !== undefined &&
        (typeof task.review?.subjectInput !== "string" ||
          !key.test(task.review.subjectInput) ||
          typeof task.review.upload !== "boolean" ||
          (task.review.receivedOutput !== undefined &&
            (typeof task.review.receivedOutput !== "string" ||
              !key.test(task.review.receivedOutput))) ||
          task.review.comparison?.component !== "DocumentComparison@1" ||
          typeof task.review.comparison.title !== "string" ||
          !task.review.comparison.title.trim() ||
          task.review.comparison.title.length > 120)) ||
      (task?.source !== undefined &&
        [task.source?.application, task.source?.capability].some(
          (field) => typeof field !== "string" || !key.test(field),
        )) ||
      (task?.replyOutput !== undefined &&
        ((!task.messageInput && !task.inlineActions) ||
          typeof task.replyOutput !== "string" ||
          !key.test(task.replyOutput))) ||
      (task?.messageInput !== undefined &&
        (typeof task.messageInput !== "string" ||
          !key.test(task.messageInput) ||
          task.messageInput === config.detail.input)) ||
      (task?.summaryOutput !== undefined &&
        (typeof task.summaryOutput !== "string" ||
          !key.test(task.summaryOutput))) ||
      [task?.application, task?.capability, task?.inputOutput].some(
        (field) => typeof field !== "string" || !key.test(field),
      ) ||
      typeof task.label !== "string" ||
      !task.label.trim() ||
      task.label.length > 80,
  ) ||
  new Set(detailTasks.map((t) => t.inputOutput)).size !== detailTasks.length
)
  throw Error("Invalid case task bindings");
if (config.inboxOnly !== undefined && (typeof config.inboxOnly !== "boolean" ||
    (config.inboxOnly && (!config.entry || !config.workQueues || detailTasks.length || config.documents || config.schedules))))
  throw Error("Inbox-only workspaces require a signed entry and work queues without case tasks");
if (config.detail.afterSummary !== undefined) {
  const section = actionSectionSchema.safeParse(config.detail.afterSummary);
  if (!section.success || config.inboxOnly || boundRows.length ||
      Boolean(section.data.upload) !== Boolean(config.detail.submissionRequestOutput))
    throw Error("Invalid after-summary action section");
}
if (config.simulation && (auth.mode !== "local" || !config.workQueues ||
    !Array.isArray(config.simulation.steps) || !config.simulation.steps.length ||
    config.simulation.steps.length > 64)) throw Error("Invalid local simulation");
const output = resolve(process.argv[3]);
await mkdir(output, { recursive: true });
await build({
  entryPoints: [fileURLToPath(new URL("./workspace.tsx", import.meta.url))],
  outfile: resolve(output, "app.js"),
  bundle: true,
  platform: "browser",
  format: "iife",
  jsx: "automatic",
  minify: true,
});
const css = await readFile(resolve(output, "app.css"), "utf8");
const bindings = JSON.stringify(config).replaceAll("<", "\\u003c");
await writeFile(
  resolve(output, "index.html"),
  `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="referrer" content="no-referrer"><title>Fastgentic workspace</title><link rel="icon" type="image/png" href="data:image/png;base64,${logo}"><script id="workspace-auth" type="application/json">${deployment}</script><style>${css}</style><div id="root"></div><script id="workspace-bindings" type="application/json">${bindings}</script><script defer src="/app.js"></script></html>`,
);
