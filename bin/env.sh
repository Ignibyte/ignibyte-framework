# shellcheck shell=bash
# =============================================================================
# bin/env.sh — the build environment. Source it, from bash or zsh:
#   . bin/env.sh
# =============================================================================
# The work lives on the desktop server (Linux, /srv/stacks/ignibyte_framework). The Mac
# mini keeps a copy that builds the same way. Both read the toolchain from
# rust-toolchain.toml: RUSTUP_TOOLCHAIN is unset so the file decides, and CI is
# unset because cargo turns incremental builds off when it is set.
# ~/.local/bin holds shellcheck's peers (gitleaks, typos on the server), and
# ~/.cargo/bin holds cargo, and ~/.elan/bin Lean.
case "$(uname -s)" in
    Darwin)
        # Toolchains and builds live on the Mac's external drive, shared
        # with other projects' builds: this only points at them.
        export CARGO_HOME=/Volumes/Ext/Builds/cargo-home
        export RUSTUP_HOME=/Volumes/Ext/Builds/rustup
        export CARGO_TARGET_DIR=/Volumes/Ext/Builds/target/ignibyte_framework
        export TMPDIR=/Volumes/Ext/tmp
        export PLAYWRIGHT_BROWSERS_PATH=/Volumes/Ext/Builds/playwright-browsers
        mkdir -p "$CARGO_TARGET_DIR" "$TMPDIR"
        ;;
    *)
        # The desktop server: rustup's own homes, and the repository's
        # target/ (ignored by git).
        unset CARGO_TARGET_DIR
        ;;
esac
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.elan/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
unset CI RUSTUP_TOOLCHAIN
