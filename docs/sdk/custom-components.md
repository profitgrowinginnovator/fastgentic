# Custom presentation

Build application-specific controls around useAssistant and useWorkspace. FastgenticAssistant renders streamed text through a local Answer component. The web implementation uses output with aria-live, and the native implementation uses Text with accessibilityLiveRegion. Strings returned by the signed application are displayed as text.

Register a version with ComponentCatalogue from @fastgentic/client. Supply parseProps and parseAction validators, a local render function and a submit callback that calls an authorised capability. Use supported() to list installed versions. render() takes a JSON string with exactly name, version and props. The catalogue checks byte, depth and node budgets before calling customer validators. A registration collision or unknown version raises an error. Treat unsupported required controls as a blocked interaction.

The [working NetworkTopology control](../../sdk/tests/delegation.mjs) rejects an invalid node locally and invokes the signed dispatch application for an allowed action.

For the network workspace, call client.negotiate(catalogue.supported()) before rendering a customer control. The fixture selects its preferred installed compatible NetworkTopology version from the submitted list. Missing required versions produce HTTP 426. The client rejects a response that selects any unoffered component, and negotiation confers no capability grants.
