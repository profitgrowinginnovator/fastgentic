//! Diagnostic for the qualified kernel's directory ownership primitive.
use std::{env, fs::File, path::Path};

fn main() {
    let arg = env::args_os().nth(1).expect("supply a scratch directory");
    let root = Path::new(&arg).canonicalize().unwrap();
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
