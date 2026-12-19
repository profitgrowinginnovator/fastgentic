import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  FastgenticClient,
  FastgenticError,
  type AgentInput,
  type ClientOptions,
} from "@fastgentic/client";

const Context = createContext<FastgenticClient | null>(null);
export function FastgenticProvider({
  children,
  endpoint,
  getAccessToken,
  fetch,
  allowLocalHttp,
}: ClientOptions & { children: ReactNode }) {
  const client = useMemo(
    () =>
      new FastgenticClient({ endpoint, getAccessToken, fetch, allowLocalHttp }),
    [endpoint, getAccessToken, fetch, allowLocalHttp],
  );
  return <Context.Provider value={client}>{children}</Context.Provider>;
}
export function useFastgentic() {
  const client = useContext(Context);
  if (!client) throw new Error("Mount FastgenticProvider first");
  return client;
}
export function useAssistant() {
  const client = useFastgentic();
  const active = useRef<AbortController | null>(null);
  const [text, setText] = useState("");
  const [state, setState] = useState<Record<
    string,
    string | number | boolean | null
  > | null>(null);
  const [status, setStatus] = useState<
    "idle" | "loading" | "completed" | "error"
  >("idle");
  useEffect(() => {
    setText("");
    setState(null);
    setStatus("idle");
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [client]);
  const run = useCallback(
    async (input: AgentInput) => {
      if (active.current) return;
      const current = new AbortController();
      active.current = current;
      setStatus("loading");
      setText("");
      setState(null);
      try {
        for await (const event of client.runAgent(input, current.signal)) {
          if (current.signal.aborted) return;
          if (event.type === "TEXT_MESSAGE_CONTENT")
            setText((value) => value + event.delta);
          if (event.type === "STATE_SNAPSHOT") setState(event.snapshot);
          if (event.type === "RUN_ERROR") throw new Error("Invocation failed");
        }
        if (!current.signal.aborted) setStatus("completed");
      } catch {
        if (!current.signal.aborted) {
          setState(null);
          setStatus("error");
        }
      } finally {
        if (active.current === current) active.current = null;
      }
    },
    [client],
  );
  return { run, text, state, status };
}

export function useWorkspace(
  onExecution?: (value: import("@fastgentic/client").Execution) => void,
) {
  const client = useFastgentic();
  const active = useRef<AbortController | null>(null);
  const [execution, setExecution] = useState<
    import("@fastgentic/client").Execution | null
  >(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  useEffect(() => {
    setExecution(null);
    setBusy(false);
    setError(false);
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [client]);
  async function perform(
    call: (
      signal: AbortSignal,
    ) => Promise<import("@fastgentic/client").Execution>,
  ) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError(false);
    try {
      const next = await call(controller.signal);
      if (!controller.signal.aborted) {
        setExecution(next);
        onExecution?.(next);
      }
    } catch {
      if (!controller.signal.aborted) setError(true);
    } finally {
      if (active.current === controller) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return {
    execution,
    busy,
    error,
    invoke: (application: string, capability: string, input: unknown) =>
      perform((signal) =>
        client.invoke({ application, capability, input }, signal),
      ),
    restore: (id: string) =>
      perform(async (signal) => {
        try {
          const { snapshot } = await client.executionState(id, null, signal);
          if (snapshot) return snapshot;
          throw new FastgenticError("Execution snapshot missing");
        } catch (error) {
          // Older gateways reject the unknown route before inspecting the execution.
          if (
            error instanceof FastgenticError &&
            [403, 404].includes(error.status ?? 0)
          )
            return client.snapshot(id, signal);
          throw error;
        }
      }),
    resume: (id: string) => perform((signal) => client.resume(id, signal)),
  };
}
