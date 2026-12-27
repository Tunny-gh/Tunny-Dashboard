$ErrorActionPreference = 'Stop'

# Combining targets would enable Windows/macOS AccessKit features on Unix.
foreach ($target in @(
    'x86_64-pc-windows-msvc',
    'aarch64-apple-darwin',
    'x86_64-unknown-linux-gnu',
    'x86_64-unknown-freebsd',
    'x86_64-unknown-netbsd',
    'x86_64-unknown-openbsd',
    'x86_64-unknown-dragonfly'
)) {
    $packages = cargo tree --locked --workspace --all-features --target $target --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    if ($packages -match '^zbus v') {
        throw "zbus is active on $target. Review RUSTSEC-2026-0724 before allowing this dependency."
    }
}

# Cargo.lock includes the inactive Unix adapter of accesskit_winit.
cargo audit --ignore RUSTSEC-2026-0724
exit $LASTEXITCODE
