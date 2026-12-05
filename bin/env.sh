# shellcheck shell=bash
# =============================================================================
# bin/env.sh — the Mac mini build environment. Source it, from bash or zsh:
#   . bin/env.sh
# =============================================================================
# Toolchains and builds live on the external drive. CARGO_HOME and RUSTUP_HOME
# are shared with other projects' builds: this only points at them. The target
# dir is set outright because ~/.zshenv presets another one. RUSTUP_TOOLCHAIN
# is unset so rust-toolchain.toml decides, and CI is unset because cargo turns
# incremental builds off when it is set. ~/.local/bin holds shellcheck and
# gitleaks, and ~/.cargo/bin holds cargo and typos (checked 2026-12-05; this
# Mac has no Homebrew, and node is not installed yet).
export CARGO_HOME=/Volumes/Ext/Builds/cargo-home
export RUSTUP_HOME=/Volumes/Ext/Builds/rustup
export CARGO_TARGET_DIR=/Volumes/Ext/Builds/target/ignibyte-core
export TMPDIR=/Volumes/Ext/tmp
export PLAYWRIGHT_BROWSERS_PATH=/Volumes/Ext/Builds/playwright-browsers
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
unset CI RUSTUP_TOOLCHAIN
mkdir -p "$CARGO_TARGET_DIR" "$TMPDIR"
