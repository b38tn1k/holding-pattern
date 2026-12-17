default:
    @"{{just_executable()}}" --list

# Fetch locked Rust dependencies and validate the native development toolchain.
setup:
    scripts/cargo-local fetch --locked
    scripts/cargo-local check --workspace --locked

upstream:
    scripts/upstreams

dev:
    scripts/run-desktop

sim:
    scripts/run-desktop 1

emu:
    scripts/flipper-emu start --build 2517 --profile Minimal

# Start the installed instrument with device controls, touchpad and host audio.
playtest: package
    scripts/flipper-emu playtest

playtest-stop:
    scripts/flipper-emu stop -n holding-pattern-playtest
    scripts/flipper-emu status | awk '$1 == "holding-pattern-playtest" { print; stopped = ($2 == "stopped") } END { exit !stopped }'

build-arm:
    scripts/cross flipper

package:
    scripts/package

# Prepare the binary and source sidecars together and verify both checksums.
release: package
    scripts/package-source
    scripts/verify-release --binary target/aarch64-unknown-linux-gnu/release/holding-pattern

verify-release:
    scripts/verify-release

test:
    scripts/cargo-local test --workspace --locked

render:
    mkdir -p out
    scripts/cargo-local run --release --locked -p panel -- --render out/ensemble.wav 16 3576

benchmark:
    scripts/cargo-local run --release --locked -p panel -- --bench-voices 8 3576

licenses:
    scripts/license-audit
    scripts/license-audit aarch64-unknown-linux-gnu

check:
    scripts/check

# Install optional verification tools for x86-64 Linux.
setup-tools:
    scripts/setup-development-tools

nextest:
    PATH="$PWD/.local/dev-tools/bin:$PATH" scripts/cargo-local nextest run --workspace --locked
    scripts/cargo-local test --workspace --locked --doc

audit:
    PATH="$PWD/.local/dev-tools/bin:$PATH" scripts/cargo-local audit

deny:
    PATH="$PWD/.local/dev-tools/bin:$PATH" scripts/cargo-local deny --config scripts/deny.toml --locked --target x86_64-unknown-linux-gnu check licenses sources
    PATH="$PWD/.local/dev-tools/bin:$PATH" scripts/cargo-local deny --config scripts/deny.toml --locked --target aarch64-unknown-linux-gnu --no-default-features --features flipper check licenses sources

about:
    mkdir -p out
    PATH="$PWD/.local/dev-tools/bin:$PATH" scripts/cargo-local about generate --locked --workspace --config scripts/about.toml --no-default-features --features flipper --target aarch64-unknown-linux-gnu --format json --fail -o out/arm64-licenses.json

flamegraph:
    mkdir -p out
    PATH="$PWD/.local/dev-tools/bin:$PATH" CARGO_TARGET_DIR="$PWD/target/profile-engine" CARGO_PROFILE_RELEASE_DEBUG=1 scripts/cargo-local flamegraph --no-default-features -p panel -o out/engine-flamegraph.svg -c 'record -o out/engine-perf.data -e cpu-clock:u -F 499 --call-graph dwarf,8192' -- --bench-voices 40 3576
