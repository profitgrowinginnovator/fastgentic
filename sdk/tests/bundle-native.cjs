const Metro = require("metro");
const path = require("node:path");
(async () => {
  const config = await Metro.loadConfig({
    config: path.join(__dirname, "../metro.config.cjs"),
  });
  for (const platform of ["ios", "android"])
    await Metro.runBuild(config, {
      entry: path.resolve(
        __dirname,
        "../../examples/embedded-react-native/App.jsx",
      ),
      platform,
      dev: false,
      minify: true,
      out: path.resolve(
        __dirname,
        "../../target/pr-14/" + platform + ".bundle.js",
      ),
    });
})().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
