const { getDefaultConfig, mergeConfig } = require("@react-native/metro-config");
const path = require("node:path");
module.exports = mergeConfig(getDefaultConfig(__dirname), {
  watchFolders: [path.resolve(__dirname, "../examples/embedded-react-native")],
  resolver: { nodeModulesPaths: [path.join(__dirname, "node_modules")] },
  maxWorkers: 2,
});
