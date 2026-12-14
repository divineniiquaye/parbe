// Cargo reads build instructions from stdout, so printing is the interface of a build script.
#![allow(clippy::print_stdout)]

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
