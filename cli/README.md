# Native CLI

Public commands are implemented in `src/main.rs` and `src/operations/`. Offline bundles and site operations use the Rust `bundle` and `site` commands. Cloud ingress and scheduled jobs live in `crates/ingress`. These runtime paths install and invoke no interpreter.
