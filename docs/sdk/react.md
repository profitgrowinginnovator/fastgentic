# React integration

Mount `FastgenticProvider` around the existing route that owns the interaction. Supply a stable endpoint and access-token callback. Changing either replaces the client and clears hook state. `FastgenticAssistant` accepts a request factory so a click can allocate fresh thread and run identifiers. `FastgenticWorkspace` accepts the public application name, capability name and JSON input. It displays the returned output and offers Resume for a runnable execution.

Use `useAssistant` or `useWorkspace` inside the provider to supply your own navigation, labels and presentation. The [complete React example](../../examples/embedded-react/app.jsx) shows both interaction styles.
