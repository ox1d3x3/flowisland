#!/bin/sh
# Cross-compiles from Linux. On Windows, plain `cargo build --release` is enough.
exec env RUSTC_BOOTSTRAP=1 cargo build -Zbuild-std=std,panic_abort --target x86_64-pc-windows-gnu --release "$@"
