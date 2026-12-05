#!/bin/sh
set -eu
exec 2>&1

kind="$1"
work="$(mktemp -d)"
mkdir "$work/source" "$work/home"
export HOME="$work/home"
export CARGO_HOME=/opt/cargo
export CARGO_TARGET_DIR="$work/target"
export CARGO_NET_OFFLINE=true
export CARGO_TERM_COLOR=never
export npm_config_cache=/opt/npm-cache
export CI=true

tar -xf /pipeline-source.tar -C "$work/source"
cd "$work/source"
test -f Cargo.lock

failed=0
step() {
    name="$1"
    shift
    printf '\n--- %s ---\n' "$name"
    if "$@"; then
        printf '\nPassed: %s\n' "$name"
    else
        printf '\nFailed: %s\n' "$name"
        failed=1
    fi
}

scan() {
    trivy --config /dev/null fs --skip-db-update --offline-scan --cache-dir /opt/trivy --ignorefile /dev/null "$@" .
}
step 'Vulnerability report' scan --scanners vuln --format json --output /out/vulnerabilities.json
step 'Software bill of materials' scan --format cyclonedx --output /out/sbom.cdx.json
step 'Rust formatting' cargo fmt --all -- --check
step 'Rust lint' cargo clippy --frozen --workspace --all-targets -- -D warnings

if [ "$kind" = laravel_rust_app ] && [ -f package.json ]; then
    step 'Frontend dependencies' npm ci --offline --no-audit --no-fund
    step 'Frontend lint' npm run --if-present check
    step 'Frontend typecheck' npm run --if-present types:check
    step 'Frontend tests' npm run --if-present test
    step 'Frontend assets' npm run build
fi

cat > "$work/nextest.toml" <<'EOF'
[profile.ci]
fail-fast = false
[profile.ci.junit]
path = "/out/tests.xml"
EOF

step 'Rust tests' cargo nextest --config-file "$work/nextest.toml" run --frozen --workspace --all-targets --profile ci
doctests() {
    result=0
    cargo test --frozen --workspace --doc > /out/doctests.log 2>&1 || result=$?
    cat /out/doctests.log
    return "$result"
}
step 'Rust doctests' doctests
step 'Rust coverage' cargo llvm-cov nextest --frozen --workspace --all-targets --json --output-path /out/coverage.json

app_bundle() {
    cargo metadata --frozen --no-deps --format-version 1 > "$work/metadata.json" || return
    bin="$(jq -er '[.packages[] | select(.manifest_path == (env.PWD + "/Cargo.toml")) | .targets[] | select(.kind == ["bin"]) | .name] | if length == 1 then .[0] else error("expected one root application binary") end' "$work/metadata.json")" || return
    app_arch="$1"
    target="$app_arch-unknown-linux-gnu"
    case "$app_arch" in
        aarch64) platform_name=arm64 ;;
        x86_64) platform_name=amd64 ;;
        *) return 1 ;;
    esac
    (
        if [ "$(uname -m)" != "$app_arch" ]; then
            case "$app_arch" in
                aarch64)
                    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
                    export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
                    export AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar
                    ;;
                x86_64)
                    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
                    export CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc
                    export AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar
                    ;;
            esac
        fi
        cargo build --frozen --release --target "$target" --bin "$bin" --message-format=json-render-diagnostics
    ) > "$work/build.json" || return
    exe="$(jq -er --arg bin "$bin" 'select(.reason == "compiler-artifact" and .target.name == $bin and .target.kind == ["bin"] and .executable != null) | .executable' "$work/build.json" | tail -n 1)"
    test -n "$exe" && test -f "$exe" || return 1
    bundle="$work/bundle-$platform_name"
    mkdir -p "$bundle/bin" "$bundle/resources" || return
    cp "$exe" "$bundle/bin/app" || return
    if [ -d public ]; then cp -R public "$bundle/" || return; fi
    if [ -d resources/views ]; then cp -R resources/views "$bundle/resources/" || return; fi
    tar -czf "/out/app-linux-$platform_name.tar.gz" -C "$bundle" . || return
    rm -rf -- "$bundle" "$CARGO_TARGET_DIR/$target"
}

library_package() {
    cargo package --frozen || return
    set -- "$CARGO_TARGET_DIR"/package/*.crate
    test "$#" -eq 1 && test -f "$1" || return 1
    cp "$1" /out/artifact
}

case "$kind" in
    laravel_rust_app)
        step 'Native app bundle (Linux ARM64)' app_bundle aarch64
        step 'Native app bundle (Linux x86-64)' app_bundle x86_64
        ;;
    laravel_rust_library) step 'Cargo package' library_package ;;
    *) exit 2 ;;
esac

exit "$failed"
