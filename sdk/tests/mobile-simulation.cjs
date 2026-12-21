// Run the real native starter's form and hooks with DOM-backed platform controls.
const { build } = require("esbuild");
const path = require("node:path");
const fs = require("node:fs");
const root = path.resolve(__dirname, "../..");
const out = path.resolve(process.argv[2]);
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(
  path.join(root, "examples/embedded-react/index.html"),
  path.join(out, "index.html"),
);
build({
  stdin: {
    contents: `
    import React from "react";
    import {createRoot} from "react-dom/client";
    import App from "./examples/embedded-react-native/NativeApp.jsx";
    import {FastgenticProvider,ReviewedDocumentPicker} from "@fastgentic/react-native";
    const picker = {
      requestPermission:async()=>window.simulatedPickerDecision!=="deny",
      pick:async()=>{window.simulatedOpenCount++;return null;}
    };
    window.simulatedOpenCount=0;
    createRoot(document.getElementById("root")).render(<><App previousExecution={sessionStorage.getItem("synthetic/noc/execution")} rememberExecution={record=>sessionStorage.setItem("synthetic/noc/execution",record.execution)}/><FastgenticProvider endpoint={location.origin} allowLocalHttp getAccessToken={async()=>""}><ReviewedDocumentPicker task="task" picker={picker}/></FastgenticProvider></>);
  `,
    resolveDir: root,
    loader: "jsx",
  },
  nodePaths: [path.join(root, "sdk/node_modules")],
  plugins: [
    {
      name: "simulated-native-controls",
      setup(build) {
        build.onResolve(
          { filter: /^(react-native|@json-render\/react-native)$/ },
          (args) => ({ path: args.path, namespace: "simulated" }),
        );
        build.onLoad({ filter: /.*/, namespace: "simulated" }, (args) => ({
          resolveDir: path.join(root, "sdk"),
          loader: "jsx",
          contents:
            args.path === "react-native"
              ? `
      import React from "react";
      export const Share={dismissedAction:"dismissedAction",share:async({message})=>{window.simulatedShareReference=message;return {action:"dismissedAction"};}};
      export const View=({children})=><div>{children}</div>;
      export const Text=({children})=><span>{children}</span>;
      export const ScrollView=({children})=><div>{children}</div>;
      export const TextInput=({accessibilityLabel,value,onChangeText,secureTextEntry})=><input aria-label={accessibilityLabel} value={value} type={secureTextEntry?"password":"text"} onChange={e=>onChangeText(e.target.value)}/>;
      export const Button=({title,onPress,disabled})=><button disabled={disabled} onClick={onPress}>{title}</button>;
    `
              : // Chromium uses the web renderer with the starter's own component registry.
                'export { JSONUIProvider, Renderer } from "@json-render/react";',
        }));
      },
    },
  ],
  bundle: true,
  jsx: "automatic",
  minify: true,
  outfile: path.join(out, "app.js"),
}).catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
