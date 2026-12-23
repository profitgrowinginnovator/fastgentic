// Extended, synthetic inputs for the isolated workspace factory only.
// Use the validated PMD executable copied by house-session-fixture.cjs.
// Never run against an existing store or use actual client documents.
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

module.exports = function seed({ sample, db, root, put, hash, validator }) {
  const dir = path.join(root, "samples");
  fs.mkdirSync(dir, { mode: 0o700 });
  const run = (...args) =>
    execFileSync(validator, args, { timeout: 30000, stdio: "pipe" });
  const compile = (name, text) => {
    fs.writeFileSync(name + ".md", text);
    run("compile", name + ".md", name + ".pmd");
    run("check", name + ".pmd");
  };
  const insert = (sql, ...values) =>
    db.prepare("INSERT INTO " + sql).run(...values);
  for (const sale of sample.sales) {
    insert(
      "sale VALUES(?,?,?,?)",
      sale.id,
      "Training · " + sale.city,
      sale.address,
      sale.pricePence,
    );
    for (const event of sale.events)
      insert(
        "completion_event VALUES(?,1,?,?)",
        sale.id,
        event,
        hash("training-" + sale.id + "-" + event),
      );
    for (const actor of sale.assigned)
      insert(
        "matter_assignment(tenant,actor,case_id) VALUES('local',?,?)",
        actor,
        sale.id,
      );
  }
  const first = sample.sales[0];
  for (const request of sample.requests) {
    insert(
      "matter_workspace_entry VALUES('local',?,?,?)",
      request.actor,
      first.id,
      request.actor,
    );
    insert(
      "matter_document_request(tenant,actor,case_id,request_id) VALUES('local',?,?,?)",
      request.actor,
      first.id,
      request.id,
    );
    compile(path.join(dir, request.file), request.markdown);
  }
  const stored = new Set();
  for (const doc of sample.documents) {
    const fields = [doc.case_id, doc.id, doc.rev];
    const folder = path.join(dir, fields.join("-"));
    fs.mkdirSync(folder);
    const name = path.join(folder, "document");
    const sale = sample.sales.find((item) => item.id === doc.case_id);
    const pages = path.join(folder, "pages");
    compile(
      name,
      [
        "# " + doc.title,
        sale.address + " · " + sale.id + " · Revision " + doc.rev,
        doc.body,
        "Synthetic training matter.",
      ].join("\n\n"),
    );
    run("pdf", name + ".pmd", name + ".pdf");
    run("svg", name + ".pmd", pages);
    const pmd = fs.readFileSync(name + ".pmd");
    insert(
      "matter_document(case_id,document_id,revision,title,pmd_sha256,body) VALUES(?,?,?,?,?,?)",
      ...fields,
      doc.title,
      hash(pmd),
      doc.body,
    );
    function asset(format, bytes, page = 0) {
      const digest = hash(bytes);
      if (!stored.has(digest)) put("publications/" + digest, bytes, "bytes");
      stored.add(digest);
      insert(
        "matter_document_asset VALUES(?,?,?,?,?,?,?)",
        ...fields,
        format,
        page,
        digest,
        bytes.length,
      );
    }
    asset("pmd", pmd);
    asset("pdf", fs.readFileSync(name + ".pdf"));
    const images = fs
      .readdirSync(pages)
      .sort()
      .map((file, i) => {
        const svg = fs.readFileSync(path.join(pages, file));
        asset("page", svg, i + 1);
        return (
          '<img alt="Document page" src="data:image/svg+xml;base64,' +
          svg.toString("base64") +
          '">'
        );
      });
    asset(
      "html",
      Buffer.from(
        '<!doctype html><meta charset="utf-8"><title>Case document</title>' +
          images.join(""),
      ),
    );
    for (const role of doc.roles) {
      if (!sale.assigned.includes(role))
        throw Error("Missing synthetic assignment");
      insert("matter_document_grant VALUES('local',?,?,?,?)", role, ...fields);
      if (doc.review)
        insert(
          "matter_document_review VALUES('local',?,?,?,?,0)",
          role,
          ...fields,
        );
    }
  }
};
