import { writeFileSync } from "node:fs";
import { join } from "node:path";
export function recordInstaller(stage, definitions, entity, key, types) {
  const fields = (names) => Object.fromEntries(names.map((n) => [n, types[n]]));
  return function capability(
    name,
    inputs,
    outputs,
    sql,
    statementPrefix = name,
  ) {
    const statements = [];
    for (const [mode, query] of sql) {
      const id = statementPrefix + "_" + mode;
      writeFileSync(join(stage, "statements", id + ".sql"), query);
      statements.push({
        id,
        entity,
        mode,
        parameters: inputs.map((k) => [k, k]),
        columns: mode === "write" ? [] : outputs,
      });
    }
    definitions.capabilities[name] = {
      kind: "fastgentic.sor@1",
      permissions: [
        "fs:sql",
        "invoke:sql",
        ...statements.map((s) => "sql:" + s.id),
      ].sort(),
      config: {
        schema_version: 1,
        entities: {
          [entity]: {
            key,
            fields: fields([...new Set([key, ...inputs, ...outputs])]),
            relations: [],
          },
        },
        inputs: fields(inputs),
        outputs: Object.fromEntries(outputs.map((k) => [k, k])),
        output_types: fields(outputs),
        statements,
      },
    };
  };
}
