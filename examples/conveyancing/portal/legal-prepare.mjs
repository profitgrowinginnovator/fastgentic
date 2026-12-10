import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { execFileSync } from "node:child_process";
import { root, write } from "../../travel/runtime.mjs";
import { issueCredentials } from "./credentials.mjs";
process.umask(0o077);
if (!process.argv[2])
  throw Error("Supply a new private legal workspace directory");
const dir = resolve(process.argv[2]),
  legal = join(dir, "buyerlegal");
mkdirSync(dir, { mode: 0o700 });
try {
  writeFileSync(join(dir, ".gitignore"), "*\n");
  execFileSync(
    process.execPath,
    [
      join(root, "examples/prepare.mjs"),
      "buyerlegal",
      legal,
      "--review-workspace",
    ],
    { stdio: "inherit", timeout: 240000 },
  );
  issueCredentials(dir, ["reviewer", "relief", "peer", "notify"]);
  write(join(legal, "profile.json"), {
    actor: "engine",
    event_delivery: ["review-FG-CONV-001"],
    workspace_deployment: "deployment.json",
    components: [
      "FileUpload@1",
      "RecordDetail@1",
      "TaskActions@1",
      "RiskAssessment@1",
      "DocumentEditor@1",
      "DocumentComparison@1",
      "DocumentVersionHistory@1",
    ],
    workforce_review: ["workforce", "workforce.claim@1", "workforce:list"],
    public: {
      "buyerlegal.review": ["review", "buyerlegal.review@1"],
      "buyerlegal.research": ["research", "buyerlegal.research@1"],
    },
  });
  console.log("Private legal workspace prepared", dir);
} catch (error) {
  rmSync(dir, { recursive: true, force: true });
  throw error;
}
