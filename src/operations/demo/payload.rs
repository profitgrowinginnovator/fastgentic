//! Shared by the publisher and installed CLI. Portable demo data never supplies a process.
pub(crate) fn native(header: &[u8]) -> bool {
    [
        b"MZ".as_slice(),
        b"#!",
        b"\x7fELF",
        b"\xcf\xfa\xed\xfe",
        b"\xfe\xed\xfa\xcf",
        b"\xce\xfa\xed\xfe",
        b"\xfe\xed\xfa\xce",
        b"\xca\xfe\xba\xbe",
        b"\xbe\xba\xfe\xca",
        b"\xca\xfe\xba\xbf",
        b"\xbf\xba\xfe\xca",
        b"!<arch>\n",
    ]
    .iter()
    .any(|magic| header.starts_with(magic))
}

pub(crate) fn data_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    !lower
        .split('/')
        .any(|part| matches!(part, "bin" | "libexec"))
        && ![
            ".exe", ".dll", ".so", ".dylib", ".node", ".bat", ".cmd", ".ps1", ".sh",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_native_code_and_script_entrypoints_without_rejecting_components() {
        for header in [
            b"MZ".as_slice(),
            b"\x7fELF",
            b"\xcf\xfa\xed\xfe",
            b"#!/bin/sh",
        ] {
            assert!(native(header));
        }
        assert!(!native(b"\0asm"));
        assert!(data_path("providers/example.wasm"));
        assert!(!data_path("assets/BIN/helper"));
        assert!(!data_path("tools/plugin.DLL"));
    }
}
