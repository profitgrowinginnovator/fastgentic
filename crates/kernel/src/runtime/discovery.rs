//! Isolated component introspection. The caller authenticates the publication
//! and supplies the digest from its signed inventory, never from guest data.
use super::*;
use crate::resources::StorePolicy;
use sha2::{Digest, Sha256};

pub async fn inspect_application(
    bytes: Vec<u8>,
    expected_sha256: &str,
) -> wasmtime::Result<(Vec<u8>, Vec<u8>)> {
    wasmtime::ensure!(bytes.len() <= 64 << 20, "component exceeds discovery limit");
    wasmtime::ensure!(
        hex::encode(Sha256::digest(&bytes)) == expected_sha256,
        "component digest mismatch"
    );
    let task = async {
        let component = tokio::task::spawn_blocking(move || -> wasmtime::Result<Component> {
            // Only two metadata calls run on this disposable engine. Avoid
            // optimizing the entire business application under their deadline.
            let mut config = prepared::CodeCache::engine_config(8 << 20);
            config.cranelift_opt_level(wasmtime::OptLevel::None);
            let component = Component::new(&Engine::new(&config)?, bytes)?;
            validate_application(&component)
                .map_err(|_| wasmtime::Error::msg("invalid discovery ABI"))?;
            Ok(component)
        })
        .await??;
        let mut store = Store::new(component.engine(), Meter::new(StorePolicy::default()));
        store.limiter(|meter| meter);
        store.set_fuel(10_000_000)?;
        store.fuel_async_yield_interval(Some(100_000))?;
        let mut linker = Linker::new(component.engine());
        linker.define_unknown_imports_as_traps(&component)?;
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let interface = instance
            .get_export(&mut store, None, ABI)
            .ok_or_else(|| wasmtime::Error::msg("missing application"))?
            .1;
        let mut output = [Vec::new(), Vec::new()];
        for (name, slot) in ["describe", "export-definition"]
            .into_iter()
            .zip(&mut output)
        {
            let export = instance
                .get_export(&mut store, Some(&interface), name)
                .ok_or_else(|| wasmtime::Error::msg("missing discovery export"))?
                .1;
            let func = instance.get_typed_func::<(), (DefinitionExport,)>(&mut store, export)?;
            let (DefinitionExport(value),) = func.call_async(&mut store, ()).await?;
            *slot = value.ok_or_else(|| wasmtime::Error::msg("oversize discovery response"))?;
        }
        let [description, definition] = output;
        Ok((description, definition))
    };
    tokio::time::timeout(Duration::from_secs(60), task).await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn rejects_wrong_digest_before_compiling() {
        let error = inspect_application(vec![1], &"0".repeat(64))
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "component digest mismatch");
    }
}
