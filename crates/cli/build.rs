fn main() {
    // In debug builds, clap's parser for this many commands needs more than the 1 MB stack Windows gives a program's
    // main thread: the program stops with "has overflowed its stack" before it reads its arguments. 8 MB, as on Linux.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}
