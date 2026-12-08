// All renderers, validators and action handlers come from installed customer code.
export interface ComponentDefinition<Props, Action, View> {
  name: string;
  version: number;
  parseProps(value: unknown): Props;
  parseAction(value: unknown): Action;
  render(props: Props, submit: (action: Action) => Promise<void>): View;
  submit(action: Action): Promise<void>;
}

export class ComponentCatalogue<View> {
  private entries = new Map<string, (value: unknown) => View>();

  register<Props, Action>(
    definition: ComponentDefinition<Props, Action, View>,
  ) {
    const { name, version, parseProps, parseAction, render, submit } =
      definition;
    if (
      !/^[A-Z][A-Za-z0-9]{0,63}$/.test(name) ||
      !Number.isSafeInteger(version) ||
      version < 1
    )
      throw new Error("Invalid component identity");
    const key = name + "@" + version;
    if (this.entries.has(key))
      throw new Error("Duplicate component registration");
    this.entries.set(key, (props) =>
      render(parseProps(props), async (action) => {
        await submit(parseAction(action));
      }),
    );
  }

  supported(): string[] {
    return [...this.entries.keys()].sort();
  }

  render(json: string): View {
    if (json.length > 65536 || new TextEncoder().encode(json).length > 65536)
      throw new Error("Component exceeds byte budget");
    const spec = JSON.parse(json);
    if (
      !spec ||
      typeof spec !== "object" ||
      Array.isArray(spec) ||
      Object.keys(spec).sort().join(",") !== "name,props,version" ||
      typeof spec.name !== "string" ||
      !Number.isSafeInteger(spec.version)
    )
      throw new Error("Invalid component specification");
    const entry = this.entries.get(spec.name + "@" + spec.version);
    if (!entry) throw new Error("Unsupported component version");
    const stack = [{ value: spec.props, depth: 0 }];
    let count = 0;
    while (stack.length) {
      const { value, depth } = stack.pop()!;
      if (++count > 1024 || depth > 16)
        throw new Error("Component exceeds structural budget");
      if (value !== null && typeof value === "object") {
        for (const [key, child] of Object.entries(value)) {
          if (["__proto__", "constructor", "prototype"].includes(key))
            throw new Error("Invalid property");
          stack.push({ value: child, depth: depth + 1 });
        }
      }
    }
    return entry(spec.props);
  }
}
