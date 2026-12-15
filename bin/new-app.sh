#!/bin/bash
# =============================================================================
# bin/new-app.sh — an app made and grown by recipes alone (the gate's `app` lane).
# =============================================================================
# Phase 2's exit, run on every full gate:
# 1. `ignibyte new` makes an app from Laravel's starter at the pin;
# 2. recipes grow it, and `ignibyte check` in it is green;
# 3. a model written by hand turns `ignibyte check` red, and so does a service.
#
# The app is target/new-app/shop, made afresh each run. Its build is kept in
# target/new-app-target, so Laravel Rust compiles once. The starter is
# fetched once for each pin into var/starter/<hash>; both are ignored by git.
# Written for /bin/bash 3.2.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
# shellcheck source=bin/env.sh
. "$root/bin/env.sh"

cargo build --quiet --locked -p ignibyte-recipes -p ignibyte-gates
ignibyte="$root/target/debug/ignibyte"

recipe="$root/crates/recipes/recipes/app/recipe.toml"
url=$(sed -n 's/^url = "\(.*\)"$/\1/p' "$recipe")
hash=$(sed -n 's/^hash = "\(.*\)"$/\1/p' "$recipe")
starter="$root/var/starter/$hash"
if [ ! -d "$starter" ]; then
    # Fetched beside its place and moved there whole, so a cut-off fetch is never kept.
    part="$starter.part"
    rm -rf "$part"
    mkdir -p "$part"
    git -C "$part" init --quiet
    git -C "$part" fetch --quiet --depth 1 "$url" "$hash"
    git -C "$part" checkout --quiet --detach FETCH_HEAD
    mv "$part" "$starter"
fi

home="$root/target/new-app"
rm -rf "$home"
mkdir -p "$home"
export CARGO_TARGET_DIR="$root/target/new-app-target"
export npm_config_prefer_offline=true

"$ignibyte" new shop --root "$home" --starter "$starter"
cd "$home/shop"

# Every kind of capability a recipe makes, and nothing by hand.
"$ignibyte" make:entity Invoice \
    --field number:string:40 --field total:decimal:10,2 --field paid:bool=false \
    --field owner:reference:User --owner owner --at 2026_01_01_000000
"$ignibyte" make:crud Invoice
"$ignibyte" make:entity Category --field name:string:40 --at 2026_01_01_000010
# A reference to the user's own rows, an optional one to everybody's, and a moment.
"$ignibyte" make:entity Reminder \
    --field invoice:reference:Invoice --field category:reference:Category:optional \
    --field at:datetime --field owner:reference:User --owner owner --at 2026_01_01_000020
"$ignibyte" make:crud Reminder
"$ignibyte" make:page Help
# A list with no crud behind it, one with no text to search, a form with no
# entity, and a component and a layout of the app's own.
"$ignibyte" make:list Categories --entity Category --order name --path /all-categories
"$ignibyte" make:list Unpaid --entity Invoice --column number --column total --filter paid
"$ignibyte" make:list Upcoming --entity Reminder --order at
"$ignibyte" make:form Contact --access anyone \
    --field subject:enum:sales,support --field message:text --field budget:decimal:8,2:optional
"$ignibyte" make:form Pause --field until:date
"$ignibyte" make:component Notice --about "A line the visitor must not miss."
"$ignibyte" make:layout Wide --about "A page as wide as the screen." \
    --region nav --region main --region sidebarnavigationcolumn:optional --region footer
# The parts of the app with no page, each as made.
"$ignibyte" make:service Rates --about "Knows what a currency is worth."
"$ignibyte" make:service Stock --about "Counts what is left."
"$ignibyte" make:command CloseMonth --command month:close --about "Closes the month."
"$ignibyte" make:job ChargeInvoice --about "Charges one invoice."
"$ignibyte" make:notification InvoicePaid --about "An invoice was paid."
"$ignibyte" make:middleware Served --on all --about "Marks every answer."
"$ignibyte" make:middleware Timed --about "Times every page."
"$ignibyte" make:module Billing
"$ignibyte" make:entity Payment --module billing \
    --field reference:string:40 --field amount:decimal:10,2 \
    --field owner:reference:User --owner owner --at 2026_01_01_000100
"$ignibyte" make:crud Payment
# A table named as its entity, and an alter of a reference and of a whole number past 32 bits.
"$ignibyte" make:entity News --table news --field title:string:80 --field source:reference:Category \
    --field owner:reference:User --owner owner --at 2026_01_01_000200
"$ignibyte" make:crud News
sed -i.bak -e 's/^source = { \(.*\) }$/source = { \1, optional = true }/' \
    -e 's/^title = .*$/&\nviews = { type = "bigint", default = 5000000000 }/' entities/news.entity.toml
rm entities/news.entity.toml.bak
"$ignibyte" regenerate --at 2026_01_01_000300
cargo build --quiet
"$ignibyte" surface
"$ignibyte" check

# What the app has and what makes one, from the surface just written.
"$ignibyte" find invoice --kind entity
"$ignibyte" find "queued job" --kind recipe

# refused <what> <file> <want>: the app's own check is red for the file just
# planted, and says the finding <want>.
refused() {
    echo "=== planted: a $1 written by hand ==="
    if output=$("$ignibyte" check 2>&1); then
        echo "new-app: the check passed a hand-written $1" >&2
        exit 1
    fi
    rm "$2"
    case "$output" in
        *"$3"*) printf '%s\n' "$output" | sed -n 's/^\(elsewhere .*\)/\1/p; s/^\(ignibyte: check is red.*\)/\1/p' ;;
        *) echo "new-app: the check did not say: $3" >&2; exit 1 ;;
    esac
}

planted=src/models/hand.rs
printf 'use laravel::prelude::*;\n\n#[model]\npub struct Hand {\n    pub id: u64,\n}\n' > "$planted"
refused model "$planted" "elsewhere $planted:3: a \`model\` in a file no recipe wrote for one; \`ignibyte make:entity\` makes one"

planted=src/hand.rs
printf 'use laravel::container::singleton;\n\npub struct Hand;\n\n#[singleton]\nasync fn hand() -> laravel::Result<Hand> {\n    Ok(Hand)\n}\n' > "$planted"
refused service "$planted" "elsewhere $planted:5: a \`service\` in a file no recipe wrote for one; \`ignibyte make:service\` makes one"

echo "new-app: an app made, grown and checked; a hand-written model and service refused"
