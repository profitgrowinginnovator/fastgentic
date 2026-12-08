//! Offline qualification of counts for an existing, trusted WAC artifact.
use std::{env, fs, process::ExitCode};
use wasmtime_environ::{
    ScopeVec, Tunables,
    component::{ComponentTypesBuilder, Translator},
    wasmparser::{Validator, WasmFeatures},
};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let path = args.next().expect("usage: component-count-probe FILE MAX");
    let max: u32 = args
        .next()
        .expect("missing maximum")
        .parse()
        .expect("expected integer");
    let bytes = fs::read(path).expect("read component");
    let scope = ScopeVec::new();
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    let mut types = ComponentTypesBuilder::new(&validator);
    let tunables = Tunables::default_host();
    let translator = Translator::new(&tunables, &mut validator, &mut types, &scope);
    let (translated, _) = translator
        .translate(&bytes)
        .expect("translate trusted input");
    let component = translated.component;
    println!(
        "expanded_component_instances={} core_instances={} limit={max}",
        component.num_runtime_component_instances, component.num_runtime_instances
    );
    if component.num_runtime_component_instances > max {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
