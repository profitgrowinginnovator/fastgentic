//! Diagnostic for the qualified kernel's directory ownership primitive.
use std::{env, fs::File, path::Path};

fn main() {
    let arg = env::args_os().nth(1).expect("supply a scratch directory");
    let root = Path::new(&arg).canonicalize().unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS permits opening directory handles.
        let open = || {
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(0x02000000)
                .open(&root)
        };
        match open() {
            Ok(owner) => match owner.try_lock() {
                Ok(()) => {
                    let peer = open().unwrap();
                    println!(
                        "directory handle, competing shared lock: {:?}",
                        peer.try_lock_shared()
                    );
                    drop(owner);
                    println!(
                        "directory handle after release: {:?}",
                        peer.try_lock_shared()
                    );
                }
                Err(e) => println!("directory handle, exclusive byte-range lock: {e}"),
            },
            Err(e) => println!("directory handle open: {e}"),
        }
    }
    for (depth, ancestor) in root.ancestors().enumerate() {
        let file = match File::open(ancestor) {
            Ok(file) => file,
            Err(error) => {
                println!("ancestor {depth}: File::open(directory): {error}");
                continue;
            }
        };
        match if depth == 0 {
            file.try_lock()
        } else {
            file.try_lock_shared()
        } {
            Ok(()) => println!("ancestor {depth}: directory lock acquired"),
            Err(error) => println!("ancestor {depth}: directory lock: {error}"),
        }
    }
}
