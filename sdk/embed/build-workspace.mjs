import { readFile, writeFile, mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

if (process.argv.length !== 4)
  throw Error("Usage: build-workspace.mjs workspace.json output-directory");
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
      (q) => typeof q !== "string" || !/^[A-Za-z0-9_]{1,80}$/.test(q),
    ))
)
  throw Error("Invalid work queues");
const key = /^[a-z][a-z0-9_]{0,63}$/;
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
const detailTasks =
  config.detail.tasks ??
  (config.detail.task === undefined ? [] : [config.detail.task]);
if (
  (config.detail.tasks !== undefined &&
    (!Array.isArray(config.detail.tasks) ||
      config.detail.task !== undefined)) ||
  detailTasks.length > 12 ||
  detailTasks.some(
    (task) =>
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
        (!task.messageInput ||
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
  `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Fastgentic workspace</title><style>${css}</style><div id="root"></div><script id="workspace-bindings" type="application/json">${bindings}</script><script defer src="/app.js"></script></html>`,
);
