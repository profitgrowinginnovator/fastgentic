# PR-26 — Authoritative JSON schemas and resource catalogue

## Goal

Provide an accurate, versioned, machine-readable JSON Schema and human-friendly reference for every supported Fastgentic JSON resource and definition that an LLM, editor or developer can use to author valid Fastgentic projects.

## Instructions

1. Inventory JSON accepted and emitted by the real CLI, compiler, kernel and SDK. Include application definitions/capabilities for flow, agents, knowledge, human work and records, and all other supported authorable entities; also cover infrastructure, deployment, tests, schemas, manifests, policies and bindings where relevant. Identify nested vs standalone forms, entry points, schema version, lifecycle, required dependencies and security classification. Mark runtime-only, output-only and operator-owned records distinctly.
2. Establish a single authoritative model for each supported version. Generate or maintain JSON Schema from the actual types/validation rules where possible, reducing drift. Publish stable, versioned schemas with `$schema`, `$id`, reusable definitions, descriptions, types, enum constraints, required/optional/default fields, unknown-field behavior and representative valid examples. Include dependency references and a machine-readable catalogue mapping resource type/version to schema, operation, examples and support level. Use an explicit declared JSON Schema draft and document any provider-specific subset.
3. JSON Schema alone cannot express all rules. Expose a shared validation pipeline through a library and CLI: structural errors with JSON pointers, semantic/type/reference validation, dependency availability, schema/version and compiler compatibility. Define machine-readable error codes, severity and actionable remediation. Where conditional runtime/operator data prevents validation, report the precise unresolved condition rather than claiming full validity.
4. Produce an LLM-consumable schema bundle and resource catalogue, plus optional per-resource slices, suitable for structured output/grounding and local/offline use. If a model provider supports only a schema subset, provide a documented, validated transformation; never silently discard important constraints. Include generated examples and guidance about referencing actual supported tools, versions and resources, asking clarifying questions and avoiding credentials.
5. Create human reference pages for each entity, with minimum and complete valid examples, field-by-field explanation, cross-resource references and compile/run steps. Explain precisely which JSON documents are output-only or may not be directly generated/compiled. Keep derived documentation linked to the same source as schemas.
6. Test schemas against actual repository fixtures and compiler. For all applicable resource variants cover valid and invalid samples, conditional fields, unknown fields, enums, broken references, incompatible versions and multi-resource compositions. Check schema/compiler drift and document the expected class of semantic errors that schemas alone cannot express. Verify format and published schema links in CI. Provide explicit backward-compatible versioning and migration policy.

## Acceptance

- All identified resource types appear in a machine-readable inventory with a schema or an explicit, explained status for non-authorable data; all supported authorable types have usable schemas and examples.
- The LLM bundle and human documentation are generated/versioned from the same contracts; sample definitions validate using both the schemas and the real compiler where applicable. Drift tests prevent silent divergence.
- Clear CLI/library commands can list resources, retrieve schemas and validate a project offline. Changes preserve backwards compatibility or document/test a migration.
