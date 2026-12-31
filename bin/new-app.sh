#!/bin/bash
# =============================================================================
# bin/new-app.sh — an app made and grown by recipes alone (the gate's `app` lane).
# =============================================================================
# The exits of Phases 2 and 3, and a run of Phase 4's engine, worked on every full gate:
# 1. `ignibyte new` makes an app from Laravel's starter at the pin, with nothing of React's
#    or Inertia's in it;
# 2. recipes grow it, a role and what is for it included, and `ignibyte check` in it is green;
# 3. before its product model is written, and with a route or a deleted
#    capability the model does not cover, `ignibyte trace` is red;
# 4. one change is worked as a run, `ignibyte wf`, from plan to complete, held
#    where it should be, its page of `docs/` told of and held to what it built, and
#    its record is refused once it is tampered with;
#    the hooks of both clients, run as a client runs them, refuse a write and a
#    commit out of turn, and the wall a commit made past them. Its plan waits for what an agent
#    of each client, played by script, read, and for what it decided on it. A copy of the app
#    recorded with this release is answered by it, with another `ignibyte` first in PATH, and
#    by none when the release cannot be proven;
# 5. two pages written by hand as HTML drafts go in with no run open, and come
#    out as the app's, rebuilt, alike and audited;
# 6. a model written by hand turns `ignibyte check` red, and so does a service;
# 7. the app takes its look for its own and restyles it, and is green; a
#    component short of a prop, a layout short of a region, a color no one can
#    read, a field with no label, a region drawn twice and a page open to the wrong users
#    are refused;
# 8. a counter added to a table with rows numbers them in the order of its `by`,
#    and goes on from the last, never taking a deleted number again.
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

cargo build --quiet --locked -p ignibyte-recipes -p ignibyte-gates -p ignibyte-platform -p ignibyte-project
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
# The app's scenarios run on a database of this project's own container.
SCENARIO_DATABASE_URL=$(bash "$root/bin/trial.sh" url ignibyte_new_app)
export SCENARIO_DATABASE_URL

"$ignibyte" new shop --root "$home" --starter "$starter"
cd "$home/shop"
# Nothing of React's or Inertia's: not a file, not a package, not a feature. A
# framework's own lock names what it may use and does not build.
if grep -rIil --exclude-dir={node_modules,target} --exclude=package-lock.json -E "inertia|\breact(js)?\b" .; then
    echo "new-app: the files above name React or Inertia" >&2
    exit 1
fi
if grep -E '"node_modules/(@inertiajs/|@vitejs/plugin-react|react"|react-dom")' package-lock.json; then
    echo "new-app: the packages above are React's" >&2
    exit 1
fi
if cargo tree --edges features --prefix none | grep -i inertia; then
    echo "new-app: the framework is built with Inertia" >&2
    exit 1
fi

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
"$ignibyte" make:list Categories --entity Category --filter name --sort name --total count --order name --path /all-categories
"$ignibyte" make:list Unpaid --entity Invoice --column number --column total --filter paid --filter total --total sum:total
"$ignibyte" make:list Upcoming --entity Reminder --filter invoice --filter category --sort at --order at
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
"$ignibyte" make:job CloseTill --about "Closes the day's till." --schedule "daily at 23:30" --at 2026_01_01_000030
"$ignibyte" make:notification InvoicePaid --about "An invoice was paid." --via mail,app --at 2026_01_01_000040
"$ignibyte" make:middleware Served --on all --about "Marks every answer."
"$ignibyte" make:middleware Timed --about "Times every page."
"$ignibyte" make:module Billing
"$ignibyte" make:entity Payment --module billing \
    --field reference:string:40 --field amount:decimal:10,2 --field taken_at:time:optional \
    --field owner:reference:User --owner owner --at 2026_01_01_000100
"$ignibyte" make:crud Payment
# A table named as its entity, and an alter of a reference and of a whole number past 32 bits.
"$ignibyte" make:entity News --table news --field title:string:80 --field source:reference:Category \
    --field owner:reference:User --owner owner --at 2026_01_01_000200
"$ignibyte" make:crud News
sed -i.bak -e 's/^source = { \(.*\) }$/source = { \1, optional = true }/' \
    -e 's/^title = .*$/&\nviews = { type = "bigint", default = 5000000000 }/' entities/news.entity.toml
rm entities/news.entity.toml.bak
# Dark until a visitor picks, which the scenario `from-home` reads under a light system.
sed -i.bak 's/^# theme = "dark"$/theme = "dark"/' look.toml
rm look.toml.bak
"$ignibyte" regenerate --at 2026_01_01_000300
# A role, rows that are everybody's to read and its to write, and a page for it alone.
"$ignibyte" make:role clerk --about "Stands at the till." --at 2026_01_01_000400
# One of its fields is seen by that role alone.
"$ignibyte" make:entity Coupon --field code:string:20 --field source:reference:Category:optional \
    --field "cost:decimal:6,2:optional:read(clerk)" --field starts:time=09:00 \
    --read user --write clerk --at 2026_01_01_000410
"$ignibyte" make:crud Coupon
# The shop's own settings: one row, which the clerk keeps.
"$ignibyte" make:entity Shop --single --field "name:string:80=The Shop" --field opens:string:40:optional \
    --read user --write clerk --at 2026_01_01_000415
"$ignibyte" make:crud Shop
# Rows anyone may see a part of: a page for anyone, by a unique field, of the open
# ones alone, and a slip to print for the clerk, by the row's id.
"$ignibyte" make:entity Offer --field slug:string:60 --field title:string:80 --field price:decimal:8,2 \
    --field "margin:decimal:8,2:optional:read(clerk)" --field status:enum:open,closed=open \
    --field shown_from:time=09:00 \
    --read user --write clerk --unique slug --at 2026_01_01_000420
cat >>entities/offer.entity.toml <<'TOML'

[public]
fields = ["title", "price", "shown_from"]
when = "status"
is = ["open"]
TOML
"$ignibyte" regenerate --at 2026_01_01_000430
"$ignibyte" make:crud Offer
"$ignibyte" make:page Deal --path '/deals/{offer:slug}' --access anyone
# The open offers as JSON and XML, for the sites that list them.
"$ignibyte" make:feed Offers --about "The open offers, for the sites that list them." --entity Offer \
    --field title --field price --field shown_from --order price:desc --json-path /api/offers --xml-path /feeds/offers.xml
"$ignibyte" make:page Slip --path '/offers/{offer}/slip' --layout Print --access clerk
"$ignibyte" make:page Till --access clerk
# The page that lists the users and adds one.
"$ignibyte" make:members Staff --access clerk --at 2026_01_01_000440
# A dashboard for the clerk: the coupons, which are everybody's, by the category
# they name and what they cost each month, a field the clerk alone sees; the
# invoices, which are each user's own, by whether they are paid; and the days
# since a reminder was made.
"$ignibyte" make:dashboard Takings --access clerk \
    --panel "coupons count of Coupon during month:created_at good up" \
    --panel "by_source count of Coupon by source" \
    --panel "cost sum:cost of Coupon by month:created_at as line last 6" \
    --panel "paid sum:total of Invoice by paid" \
    --panel "age days:created_at of Reminder"
# Fields with rules: a counter of each kind, a year that moves at one end, a
# field the app sets, and a check, which refuses until it is written.
"$ignibyte" make:check PostCode --about "A post code of the country."
"$ignibyte" make:entity Delivery --field "number:string:30:counter(D-,4)" --field "turn:int:counter" \
    --field "email:string:120:lower" --field "year:int:max(this_year)" --field "weight:decimal:6,2:min(5)" \
    --field sent_at:datetime:app:optional --field place:string:40:optional --field booked:bigint:optional \
    --field owner:reference:User --owner owner --at 2026_01_01_000500
"$ignibyte" make:crud Delivery
# The entity's own list: what is searched, a filter and a sum of each kind,
# and a list of everybody's rows with nothing to search.
cat >>entities/delivery.entity.toml <<'TOML'

[list]
columns = ["number", "place", "year", "weight", "booked", "email", "sent_at", "turn"]
search = ["number", "place"]
filters = ["place", "weight", "booked", "turn"]
sort = ["number", "place", "year", "weight", "booked", "email", "sent_at", "turn"]
totals = ["sum:weight", "sum:booked", "sum:turn"]
order = "weight:desc"
per_page = 15
TOML
cat >>entities/coupon.entity.toml <<'TOML'

[list]
search = []
filters = ["source"]
sort = ["code"]
TOML
"$ignibyte" regenerate --at 2026_01_01_000600
# A button for a role on a row of everybody's, and a form anyone may send, at a path of its own.
"$ignibyte" make:action VoidCoupon --about "A coupon is worth nothing from now on." --on Coupon --access clerk \
    --write Coupon --at 2026_01_01_000700
"$ignibyte" make:action SuggestCategory --about "Someone says what else the shop should sell." --access anyone \
    --write Category --path /suggest --field "what:string:40"
# A button that sets a coupon's time of day.
"$ignibyte" make:action StartEarly --about "A coupon is taken from eight." --on Coupon --access clerk \
    --write Coupon --sets starts=08:00
# A time asked for only of who wants a drive, held to the shop's hours, on each of the three
# forms a recipe makes: a crud's, an action's for anyone and one with no entity.
"$ignibyte" make:check OpeningHour --about "The shop is open from 09:00 to 18:00." --of time
python3 - <<'PY'
import re
path = "src/checks/opening_hour.rs"
text = open(path).read()
body = """    if time < civil::time(9, 0, 0, 0) || time > civil::time(18, 0, 0, 0) {
        return Err("The :attribute is outside 09:00 to 18:00.".to_owned());
    }
    Ok(())
}
"""
text, bodies = re.subn(r"(?s)    // Say here what is refused.*\Z", lambda _: body, text)
text, uses = re.subn(r"use laravel::time::civil::Time;", "use laravel::time::civil::{self, Time};", text)
if (bodies, uses) != (1, 1):
    raise SystemExit(f"new-app: {path} is not as `make:check` wrote it")
open(path, "w").write(text)
PY
lead=(--field name:string:80 --field "kind:enum:question,drive=question"
    --field "drive_at:time:optional:required_if(kind,drive):check(OpeningHour):label(Drive at (09:00 to 18:00))")
"$ignibyte" make:entity Lead "${lead[@]}" --read user --write clerk --at 2026_01_01_000720
"$ignibyte" make:crud Lead
"$ignibyte" make:action AskDrive --about "Someone asks about a car, or to drive it." --access anyone \
    --write Lead --path /ask-drive "${lead[@]}"
cat >src/actions/ask_drive.rs <<'RUST'
//! The action `AskDrive`: someone asks about a car, or to drive it.

use laravel::model::create;

use crate::actions::half::ask_drive::{AskDriveKind, Input};
use crate::models::{Lead, LeadKind};

/// Keeps what was asked, and goes back to the form.
pub async fn run(input: &Input) -> laravel::Result<String> {
    create!(Lead {
        name: input.name.clone(),
        kind: match input.kind {
            AskDriveKind::Question => LeadKind::Question,
            AskDriveKind::Drive => LeadKind::Drive,
        },
        drive_at: input.drive_at,
    })
    .await?;

    Ok("/ask-drive".to_owned())
}
RUST
"$ignibyte" make:form DriveTimes "${lead[@]}"
# A member of the staff an action asks for, held to a role, by whoever is signed in.
"$ignibyte" make:action HandCoupon --about "A coupon is handed to a clerk to look after." --on Coupon --access user \
    --write Coupon --field to:reference:User
cat >>actions/hand_coupon.action.toml <<'TOML'

[only.to]
field = "role"
is = ["clerk"]
says = "They do not stand at the till."
TOML
"$ignibyte" regenerate --at 2026_01_01_000710
"$ignibyte" make:form Arrival --field "post_code:string:10:check(PostCode)" --field "year:int:min(this_year-1)"
cargo build --quiet
"$ignibyte" surface

# red <what> <want>: the trace is red, and says the finding <want>.
red() {
    echo "=== traced: $1 ==="
    if output=$("$ignibyte" trace 2>&1); then
        echo "new-app: the trace passed $1" >&2
        exit 1
    fi
    case "$output" in
        *"$2"*) echo "$2" ;;
        *) printf '%s\n' "new-app: the trace did not say: $2" "$output" >&2; exit 1 ;;
    esac
}
# A block on every page but one, those made later too, and one for a role beside a crud's rows,
# drawn again as a coupon is written.
"$ignibyte" make:block OpeningHours --about "When the shop is open." --region main --on '*' --except /sign-in \
    --access anyone --weight -10
"$ignibyte" make:block TillNotes --about "What the next clerk must know." --region aside --on '/coupons/*' --access clerk \
    --live Coupon --at 2026_01_01_000800
red "an app that does not say what it is for" "\`ignibyte make:product\` writes it"
"$ignibyte" make:product --promise "Sends invoices and says which are paid." \
    --audience "A shop with one clerk."
red "an app with no capability" "untold page:invoices/index:"

# crud <capability> <Entity> <table> [<option>…]: the capability that keeps an entity's rows.
crud() {
    capability=$1 entity=$2 table=$3
    shift 3
    "$ignibyte" make:capability "$capability" --about "Keep them in order." --use "entity:$entity" \
        --use "page:$table/index" --use "page:$table/create" --use "page:$table/show" --use "page:$table/edit" \
        --use "route:DELETE /$table/{id}" --rule own-rows \
        --starts "/$table" --step "look at it" --outcome "it says there is none yet" "$@"
}
crud send-invoice Invoice invoices
crud set-reminder Reminder reminders
crud take-payment Payment payments
crud read-news News news
red "a role that does nothing" "untold role:clerk:"
crud log-delivery Delivery deliveries
crud give-coupon Coupon coupons --actor clerk --use page:till --use page:staff --use page:staff/member --use page:takings \
    --use action:VoidCoupon --use action:HandCoupon \
    --use entity:Shop --use page:shops/show --use page:shops/edit \
    --use entity:Offer --use page:offers/index --use page:offers/create --use page:offers/show \
    --use page:offers/edit --use "route:DELETE /offers/{id}" --use page:slip --use action:StartEarly \
    --use entity:Lead --use page:leads/index --use page:leads/create --use page:leads/show --use page:leads/edit \
    --use "route:DELETE /leads/{id}"
"$ignibyte" make:capability run-shop --about "Everything else." --actor anyone --scenario from-home \
    --use entity:Category --use page:welcome --use page:help --use page:categories --use page:deal \
    --use page:members/invited \
    --use feed:Offers --use page:unpaid --use page:upcoming --use page:contact --use page:pause --use page:arrival \
    --use page:drive-times --use action:AskDrive \
    --use job:CloseTill --use command:jobs:run --use page:inbox/index --use "route:POST /inbox/{id}" \
    --use command:month:close --use job:ChargeInvoice --use action:SuggestCategory --use block:OpeningHours --use block:TillNotes \
    --starts / --step "sign in" --outcome "the account page has the name"
# `make:product` left what the shell wrote untold. The home page is the shop's now.
red "a home page that is told twice" "told page:welcome: a capability uses it"
python3 - <<'PY'
import re
path = "product/product.toml"
text = open(path).read()
text, count = re.subn(r'\n\[\[untold\]\]\nuse = "page:welcome"\nreason = .*\n', "", text)
if count != 1:
    raise SystemExit(f"new-app: {path} must leave `page:welcome` untold once")
open(path, "w").write(text)
PY
red "a scenario nobody wrote" "unproved tests/product/run-shop/from-home.spec.ts: a step is not written"
# prove <capability> <scenario> <starts> <step> <outcome>: the spec's three
# `unwritten`s, in order, written as these bodies.
prove() {
    python3 - "$@" <<'PY'
import sys
capability, scenario, *bodies = sys.argv[1:]
path = f"tests/product/{capability}/{scenario}.spec.ts"
text = open(path).read()
for body in bodies:
    text = text.replace(", unwritten]", f", async ({{ page }}) => {{\n{body}\n}}]", 1)
text = text.replace("import { scenario, unwritten } from '../scenario';", "import { expect } from '@playwright/test';\n\nUSEDimport { scenario } from '../scenario';")
lines = ""
for module, names in (("app", ("createUser", "signIn")), ("shared", ("arrive",))):
    used = [name for name in names if f"{name}(" in text]
    lines += f"import {{ {', '.join(used)} }} from '../{module}';\n" if used else ""
text = text.replace("USED", lines)
text = text.replace("Write what each step does in place of `unwritten`; the names are the model's.", "")
open(path, "w").write(text)
PY
}
# What each of these scenarios begins with is written once, in the file they share.
sed -i "s|^import type { Locator, Page } from '@playwright/test';|&\n\nimport { createUser, signIn } from './app';|" \
    tests/product/shared.ts
cat >>tests/product/shared.ts <<'TS'

/** Signs in a new user, of `role` when it is given. */
export async function arrive(page: Page, role?: string): Promise<void> {
    await signIn(page, createUser('Ada', role));
}
TS
for pair in send-invoice:invoices set-reminder:reminders take-payment:payments read-news:news \
    log-delivery:deliveries \
    give-coupon:coupons:clerk; do
    rest=${pair#*:}
    table=${rest%%:*}
    # A pair with a third part has the role of the user who does it.
    role=
    if [ "$rest" != "$table" ]; then role=", '${rest#*:}'"; fi
    prove "${pair%%:*}" "${pair%%:*}" \
        "await arrive(page$role);" "await page.goto('/$table');" \
        "await expect(page.locator('[data-region=\"main\"]')).toContainText('yet.');"
done
prove run-shop from-home "await page.goto('/');
await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');" "await signIn(page, createUser('Ada'));" \
    "await expect(page.locator('[data-region=\"main\"]')).toContainText('Ada');"
npx --no-install vp check --fix >/dev/null
"$ignibyte" make:rule own-rows --says "A clerk sees their own rows." \
    --held-by scenario:send-invoice/send-invoice
# The change as its spec has it, from the model.
answers=(--answer "see=as the capability says")
for question in change private delete told kept amount; do
    answers+=(--assume "$question=nothing that is not there already")
done
"$ignibyte" make:spec send-invoices --intent "The shop sends an invoice." \
    --capability send-invoice --recipe "make:crud Invoice" "${answers[@]}"
"$ignibyte" surface
"$ignibyte" check

# A route no capability covers, and a capability taken away.
cp src/routes/web.rs "$home/web.rs"
sed -i.bak 's|^    route.get("/", welcome::show);|&\n    route.get("/hello", welcome::show);|' src/routes/web.rs
cargo build --quiet
"$ignibyte" surface
red "a route with no capability" "untold route:GET /hello:"
mv "$home/web.rs" src/routes/web.rs
# The copy is older than the build; cargo must see the change.
touch src/routes/web.rs
rm src/routes/web.rs.bak
cargo build --quiet
mv product/capabilities/read-news.toml "$home/"
"$ignibyte" surface
red "a capability deleted" "untold entity:News:"
mv "$home/read-news.toml" product/capabilities/
"$ignibyte" surface
"$ignibyte" trace

# A scenario that no longer holds.
sed -i.bak "s/toContainText('Ada')/toContainText('Grace')/" tests/product/run-shop/from-home.spec.ts
echo "=== planted: an outcome that is false ==="
if output=$("$ignibyte" scenarios 2>&1); then
    echo "new-app: the scenarios passed a false outcome" >&2
    exit 1
fi
printf '%s\n' "$output" | sed -n 's/^  \([0-9]* \(passed\|failed\)\)/\1/p'
mv tests/product/run-shop/from-home.spec.ts.bak tests/product/run-shop/from-home.spec.ts
# No scenario of the shop moves the clock, so nothing of one is written or built.
for path in tests/product/clock.ts target/clock "$CARGO_TARGET_DIR/debug/ignibyte-clock"; do
    if [ -e "$path" ]; then
        echo "new-app: $path is there, and no scenario moves the clock" >&2
        exit 1
    fi
done

# One change worked as a run, from plan to complete.
# saved <message>: the app's files as they are, in its own history. Without a
# repository of its own git would find this one, above it.
saved() {
    [ -d .git ] || { echo "new-app: the app has no repository of its own" >&2; exit 1; }
    git add --all
    git -c user.name=lane -c user.email=lane@example.invalid commit --quiet --message "$1"
}
# held <what> <want>: the phase the run is at is held, and the run says <want>.
held() {
    echo "=== held: $1 ==="
    if output=$("$ignibyte" wf pass 2>&1); then
        echo "new-app: the run passed $1" >&2
        exit 1
    fi
    case "$output" in
        *"$2"*) echo "$2" ;;
        *) printf '%s\n' "new-app: the run did not say: $2" "$output" >&2; exit 1 ;;
    esac
}
# faulty <what> <want>: the audit is red for <what>, and says <want>.
faulty() {
    echo "=== audited: $1 ==="
    if output=$("$ignibyte" audit 2>&1); then
        echo "new-app: the audit passed $1" >&2
        exit 1
    fi
    case "$output" in
        *"$2"*) printf '%s\n' "$output" | grep -F -m 1 -- "$2" ;;
        *) printf '%s\n' "new-app: the audit did not say: $2" "$output" >&2; exit 1 ;;
    esac
}
# explained <page> <title> <words>: every file `ignibyte wiki check` says no section
# explains is named by a new page, <page>, which says <words>.
explained() {
    files=$("$ignibyte" wiki check 2>&1 | sed -n 's/^  bare \(.*\) is changed, .*$/\1/p')
    [ -n "$files" ] || { echo "new-app: no file is owed a section for $1" >&2; exit 1; }
    printf '# %s\n\n<!-- explains\n%s\n-->\n\n%s\n' "$2" "$files" "$3" > "$1"
    "$ignibyte" wiki record "$1"
    "$ignibyte" wiki check
}
saved "A shop"
git ls-files --error-unmatch .claude/settings.json .codex/hooks.json

# asked <0|2> <want> <path> <tool> <input>: each client's hook, its command line
# taken from its own file and run with PATH as <path>, answers the exit code
# and says <want>.
asked() {
    for hooks in .claude/settings.json .codex/hooks.json; do
        line=$(python3 -c 'import json, sys
print(json.load(open(sys.argv[1]))["hooks"]["PreToolUse"][0]["hooks"][0]["command"])' "$hooks")
        sent=$(python3 -c 'import json, sys
print(json.dumps({"session_id": "asked", "hook_event_name": "PreToolUse", "tool_use_id": "asked", "cwd": sys.argv[1],
                  "tool_name": sys.argv[2], "tool_input": json.loads(sys.argv[3])}))' "$PWD" "$4" "$5")
        code=0
        output=$(printf '%s' "$sent" | PATH="$3" CLAUDE_PROJECT_DIR="$PWD" /bin/sh -c "$line" 2>&1) || code=$?
        # A call that was let through is made, and then it is over.
        if [ "$code" = 0 ]; then
            printf '%s' "${sent/PreToolUse/PostToolUse}" | "$ignibyte" wf after >/dev/null
        fi
        case "$code:$output" in
            "$1:"*"$2"*) echo "$hooks: $code $output" ;;
            *) printf '%s\n' "new-app: $hooks must answer $1 with: $2" "it answered $code: $output" >&2; exit 1 ;;
        esac
    done
}
# told <session> <want>: once a call of <session> is over, each client's hook, its command
# line taken from its own file, answers 0 and tells the agent <want>; nothing, when <want>
# is empty.
told() {
    for hooks in .claude/settings.json .codex/hooks.json; do
        for event in PostToolUse PostToolUseFailure; do
            line=$(python3 -c 'import json, sys
hooks = json.load(open(sys.argv[1]))["hooks"].get(sys.argv[2])
print(hooks[0]["hooks"][0]["command"] if hooks else "")' "$hooks" "$event")
            # Codex has no event of its own for a call that failed.
            [ -n "$line" ] || continue
            sent=$(python3 -c 'import json, sys
print(json.dumps({"session_id": sys.argv[1], "hook_event_name": sys.argv[2], "cwd": sys.argv[3],
                  "tool_name": "Bash", "tool_input": {"command": "true"}}))' "$1 $hooks $event" "$event" "$PWD")
            output=$(printf '%s' "$sent" | PATH="$(dirname "$ignibyte"):$PATH" CLAUDE_PROJECT_DIR="$PWD" /bin/sh -c "$line" 2>&1) ||
                { echo "new-app: $hooks refused a call that is over: $output" >&2; exit 1; }
            case "$output" in
                *"\"additionalContext\":"*"$2"*) [ -n "$2" ] && echo "$hooks: $event told: $2" ;;
                "") [ -z "$2" ] || { echo "new-app: $hooks did not tell: $2" >&2; exit 1; } ;;
                *) printf '%s\n' "new-app: $hooks must tell: $2" "it told: $output" >&2; exit 1 ;;
            esac
        done
    done
}
# agent <claude|codex> call <command>: the client makes one call of its shell, alone in an
# answer. Each hook its own file names for the call is run as the client runs it, and what
# the command printed is printed.
# agent <claude|codex> learn <addresses>: it reads them with `ignibyte wf read`, a page in
# each call, and names each page in the next, as the page says. No model is asked.
agent() {
    PATH="$(dirname "$ignibyte"):$PATH" python3 - "$home" "$@" <<'PY'
import json, os, pathlib, re, subprocess, sys

home, kind, what, text = sys.argv[1:]
app = os.getcwd()
kept = pathlib.Path(home) / f"agent-{kind}"
count = int(kept.read_text()) if kept.exists() else 0
file = {"claude": ".claude/settings.json", "codex": ".codex/hooks.json"}[kind]
turn = {"claude": "prompt_id", "codex": "turn_id"}[kind]


def tell(event, **more):
    """Runs the hooks of the event, and gives what they hand the agent."""
    sent = {"session_id": f"{kind}-session", "cwd": app, "hook_event_name": event, turn: "turn"}
    handed = ""
    for group in json.load(open(file))["hooks"].get(event, []):
        for hook in group["hooks"]:
            over = subprocess.run(["/bin/sh", "-c", hook["command"]], input=json.dumps(sent | more), text=True,
                                  capture_output=True, env=os.environ | {"CLAUDE_PROJECT_DIR": app})
            if over.returncode:
                sys.exit(f"new-app: {file} refused {event}: {over.stderr}")
            if over.stdout:
                handed += json.loads(over.stdout)["hookSpecificOutput"]["additionalContext"]
    return handed


def call(command):
    """Makes one call; what it printed, what its hook handed over, and its exit code."""
    global count
    count += 1
    kept.write_text(str(count))
    if kind == "codex":
        request = {"kind": "sampling", "request_id": f"{kind}-request-{count}", "attempt_number": 1,
                   "thread_id": f"{kind}-session"}
        tell("PreModelRequest", **request)
        tell("PostModelRequest", **request, status="completed", response_id=f"response-{count}")
    made = {"tool_name": "Bash", "tool_input": {"command": command}, "tool_use_id": f"{kind}-call-{count}"}
    tell("PreToolUse", **made)
    over = subprocess.run(["/bin/bash", "-c", command], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    printed = over.stdout.rstrip()
    handed = tell("PostToolUse", **made, tool_response=printed if kind == "codex" else {"stdout": printed})
    if kind == "claude":
        tell("PostToolBatch", tool_calls=[made | {"tool_response": printed}])
    return printed, handed, over.returncode


if what == "call":
    printed, _, code = call(text)
    print(printed)
    sys.exit(code)
page = pages = 1
while page <= pages:
    printed, handed, code = call(f"ignibyte wf read --page {page} {text}")
    shown = re.match(r"<<< page \d+ of (\d+), ", printed)
    name = re.search(r" challenge ([0-9a-f]{32})", handed) if kind == "codex" else \
        re.search(r", token ([0-9a-f]{32})(?!.*, token )", printed, re.S)
    if code or not shown or not name:
        sys.exit(f"new-app: no page came: {printed}{handed}")
    pages = int(shown[1])
    said, _, code = call(f"ignibyte wf read --took {name[1]}")
    if code:
        sys.exit(f"new-app: the page was not named: {said}")
    page += 1
print(f"new-app: {kind} read {pages} page(s): {text}")
PY
}
with="$(dirname "$ignibyte"):/usr/bin:/bin"
write='{"file_path": "src/early.rs", "content": ""}'
patch='{"command": "*** Begin Patch\n*** Add File: src/early.rs\n+x\n*** End Patch"}'
echo "=== the hooks ==="
asked 2 "no run is open" "$with" Write "$write"
asked 2 "no run is open" "$with" apply_patch "$patch"
asked 2 "is not in PATH" /usr/bin:/bin Write "$write"
asked 0 "" "$with" Write '{"file_path": "docs/note.md", "content": ""}'

# The same app, recorded: its own release answers, whatever PATH holds, or none does.
echo "=== the hooks of a recorded app ==="
app=$PWD
git clone --quiet "$app" "$home/recorded"
cd "$home/recorded"
tools="$(dirname "$ignibyte")"
# This tree has no commit yet, so the release has a made-up one. Its document is of the trial's
# lock, which it is released with: a new app has the engine's same packages, or is refused.
revision=1310000000000000000000000000000000000000
"$tools/ignibyte-project" provider --profile "$root/crates/project/profiles/rust.toml" --revision "$revision" \
    --lock "$root/trial/Cargo.lock" --build "ignibyte=$ignibyte" --build "ignibyte-gates=$tools/ignibyte-gates" \
    --out "$home/release.json"
"$tools/ignibyte-platform" install --home "$home/common" --provider "$home/release.json" \
    --tool "ignibyte=$ignibyte" --tool "ignibyte-gates=$tools/ignibyte-gates" >/dev/null
"$tools/ignibyte-project" record . --provider "$home/release.json" >/dev/null
mkdir "$home/decoy"
printf '#!/bin/sh\necho "$*" >>"%s"\n' "$home/decoy/started" >"$home/decoy/ignibyte"
chmod +x "$home/decoy/ignibyte"
other="$home/decoy:/usr/bin:/bin"
lines=$("$home/common/bin/ignibyte" env)
eval "$(printf '%s\n' "$lines" | grep -v '^export PATH=')"
# A word of the release, typed below the app with the common command first in PATH.
mkdir -p src/http
if ! (cd src/http && eval "$lines" && [ "$(command -v ignibyte)" = "$home/common/bin/ignibyte" ] &&
    ignibyte find invoice --kind entity) >"$home/typed" 2>&1 ||
    ! grep -qxF '  entities/invoice.entity.toml' "$home/typed"; then
    echo "new-app: the common command did not hand a word to the app's release:" >&2
    cat "$home/typed" >&2
    exit 1
fi
asked 2 "no run is open" "$other" Write "$write"
asked 0 "" "$other" Write '{"file_path": "docs/note.md", "content": ""}'
# A package more: the hooks go on, or none could mend the lock.
printf '\n# more\n' >>Cargo.lock
asked 2 "no run is open" "$other" Write "$write"
git checkout --quiet Cargo.lock
# The app's formatter takes the record as its contract writes it, and in no other form.
ln -s "$app/node_modules" node_modules
./node_modules/.bin/vp fmt --check .ignibyte/project.json >/dev/null
cp .ignibyte/project.json "$home/project.json"
sed -i.bak 's/^  /    /' .ignibyte/project.json
rm .ignibyte/project.json.bak
if ./node_modules/.bin/vp fmt --check .ignibyte/project.json >/dev/null 2>&1; then
    echo "new-app: the formatter took a record that is not as its contract writes it" >&2
    exit 1
fi
rm .ignibyte/project.json
ln -s nowhere .ignibyte/project.json
asked 2 "unsafe-path: " "$other" Write "$write"
rm .ignibyte/project.json
mv "$home/project.json" .ignibyte/project.json
mv "$home/common/releases" "$home/moved"
asked 2 "provider-missing: " "$other" Write "$write"
mv "$home/moved" "$home/common/releases"
unset IGNIBYTE_PAIR
asked 2 "set IGNIBYTE_PAIR" "$other" Write "$write"
unset IGNIBYTE_RELEASES
if [ -e "$home/decoy/started" ]; then
    echo "new-app: a hook of the recorded app started the \`ignibyte\` in PATH" >&2
    exit 1
fi
cd "$app"

"$ignibyte" wf start take-returns
asked 2 "is at \`plan\`" "$with" Write "$write"
asked 2 "the run \`take-returns\` is open" "$with" Bash '{"command": "git commit -m early"}'
# Nothing is drafted before what the change touches came back, in either client's way.
returns=(ignibyte make:capability take-return --about "Say how an order comes back." --use page:returns --use entity:Coupon
    --starts /returns --step "read the page" --outcome "it is titled Returns")
asked 2 "ignibyte wf read" "$with" Write '{"file_path": "product/capabilities/take-return.toml", "content": ""}'
if output=$("$ignibyte" "${returns[@]:1}" 2>&1); then
    echo "new-app: a capability was drafted with nothing read" >&2
    exit 1
fi
printf '%s\n' "$output" | grep -F 'ignibyte wf read'
agent claude learn "--for 'a user reads how to send an order back' entity:Coupon capability:take-return page:returns recipe:make:page"
agent claude call "$(printf '%q ' "${returns[@]}")"
agent claude call "$(printf '%q ' ignibyte make:spec take-returns --intent "A user reads how to send an order back." \
    --capability take-return --recipe "make:page Returns" "${answers[@]}")"
held "a plan that says nothing of what it read" "undecided entity:Coupon"
cat >"$home/decision" <<'TOML'

[[decision]]
id = "who-reads"
revision = 1
says = "Every signed-in user reads the page, as each may read a coupon."
because = "keeps"
from = ["entity:Coupon"]
states = { read = "user" }
holds = ["scenario:take-return/take-return"]
TOML
agent claude call "cat '$home/decision' >>specs/take-returns.spec.toml"
agent claude call "ignibyte regenerate"
# What the trace would be red for at `code` holds the plan, where it can be mended.
sed -i.bak 's|"page:returns"|"page:sign-in", &|' product/capabilities/take-return.toml
"$ignibyte" regenerate
held "a plan that tells a page twice" "told page:sign-in: a capability uses it"
mv product/capabilities/take-return.toml.bak product/capabilities/take-return.toml
"$ignibyte" regenerate
"$ignibyte" wf pass
"$ignibyte" wf status | grep -F 'who-reads@1 entity:Coupon returned, cited'
held "code with nothing built" "check:trace is red"
told one ""
"$ignibyte" make:page Returns
told one "bare src/http/handlers/returns.rs"
told one ""
cargo build --quiet
"$ignibyte" surface
prove take-return take-return "await signIn(page, createUser('Ada'));" "await page.goto('/returns');" \
    "await expect(page.getByRole('heading', { level: 1, name: 'Returns' })).toBeVisible();"
npx --no-install vp check --fix >/dev/null
printf '# wider\n' >> rustfmt.toml
held "a ruler the spec does not name" "rustfmt.toml measures the change"
git checkout --quiet -- rustfmt.toml
# What the run built is owed a section, and one that is behind its file is owed new words.
held "a page's files that no section explains" "bare pages/returns.page.toml"
explained docs/returns.md "How an order comes back" "A user opens /returns, which says how to send an order back."
told one ""
printf '\n// It reads no row.\n' >> src/http/handlers/returns.rs
told one "docs/returns.md:1"
if "$ignibyte" wiki record docs/returns.md; then
    echo "new-app: a hash was taken for an update" >&2
    exit 1
fi
held "a section behind its file" "docs/returns.md:1"
printf 'The page reads no row, so it is the same for every user.\n' >> docs/returns.md
"$ignibyte" wiki record docs/returns.md
"$ignibyte" wf pass
# What everyone who reads a coupon sees of it, and not the cost, is said then.
"$ignibyte" wf status | grep -F 'Coupon, for "user": code, source'
printf '\n// Looked at once more.\n' >> tests/product/take-return/take-return.spec.ts
held "a change after code passed" "the app is not as code passed on it"
"$ignibyte" wf reopen code --because "a comment came after it"
"$ignibyte" wf pass
"$ignibyte" wf pass
# A gap may be told at any phase, and is no document.
echo "The till has no drawer." >GAPS.md
mv docs/returns.md "$home/returns.md"
held "a document taken away" "bare src/http/handlers/returns.rs"
if "$ignibyte" wf pass --because "no reader needs it"; then
    echo "new-app: a reason was taken for an update" >&2
    exit 1
fi
mv "$home/returns.md" docs/returns.md
rm GAPS.md
"$ignibyte" wf pass
"$ignibyte" wf pass
grep -q '^state = "done"$' specs/take-returns.spec.toml
asked 2 "cannot be told before it runs" "$with" Bash '{"command": "git add -A && git commit -m done"}'
git add --all
git rm --quiet --cached docs/returns.md
asked 2 "bare src/http/handlers/returns.rs" "$with" Bash '{"command": "git commit -m done"}'
git add --all
asked 0 "" "$with" Bash '{"command": "git commit -m done"}'
saved "Say how an order comes back"
"$ignibyte" wf wall --since HEAD~1

# walled <what> <want>: in a clone of the app whose last commit is taken back,
# the files as they are now are committed past the hooks, and the wall says
# <want>.
walled() {
    echo "=== walled: $1 ==="
    git add --all
    git -c user.name=lane -c user.email=lane@example.invalid commit --quiet --message "$1"
    if output=$("$ignibyte" wf wall 2>&1); then
        echo "new-app: the wall let through $1" >&2
        exit 1
    fi
    case "$output" in
        *"$2"*) echo "$output" ;;
        *) printf '%s\n' "new-app: the wall did not say: $2" "$output" >&2; exit 1 ;;
    esac
    git reset --quiet --soft HEAD~1
}
git clone --quiet . "$home/walled"
(
    cd "$home/walled"
    git reset --quiet --soft HEAD~1
    cp runs/take-returns.run.jsonl "$home/whole"
    grep -v '"event":"passed","phase":"test"' "$home/whole" > runs/take-returns.run.jsonl
    walled "a run that skipped test" "is out of order: the run is at \`test\`"
    sed '/"event":"passed","phase":"test"/,$d' "$home/whole" > runs/take-returns.run.jsonl
    walled "a run left at test" "the run \`take-returns\` is at \`test\`"
    # What a decision rests on, altered in the record with its chain made whole again.
    python3 - "$home/whole" runs/take-returns.run.jsonl <<'PY'
import hashlib, re, sys
whole = open(sys.argv[1]).read()
passage = re.search(r"source:who-reads@1 now (sha256:[0-9a-f]{64}) ", whole)[1]
previous = "none"
with open(sys.argv[2], "w") as out:
    for line in whole.replace(passage, "sha256:" + "0" * 64).splitlines():
        line = re.sub(r'"previous":"[^"]*","hash":"[^"]*"}$', f'"previous":"{previous}"', line)
        previous = "sha256:" + hashlib.sha256((line + "}").encode()).hexdigest()
        out.write(f'{line},"hash":"{previous}"}}\n')
PY
    walled "a decision on a passage no commit has" "\`who-reads@1\` rests on entity:Coupon"
    cp "$home/whole" runs/take-returns.run.jsonl
    mv docs/returns.md "$home/returns.md"
    walled "a run whose page was left behind" "bare src/http/handlers/returns.rs"
    mv "$home/returns.md" docs/returns.md
    rm runs/take-returns.run.jsonl
    walled "a change with no run" "no completed run made it what it is"
)

# The record with a phase taken out, and with a line edited.
record=runs/take-returns.run.jsonl
cp "$record" "$home/record"
# broken <what> <want>: no command of the run's works on the record as it is.
broken() {
    echo "=== planted: a record with $1 ==="
    if output=$("$ignibyte" wf status 2>&1); then
        echo "new-app: the engine took a record with $1" >&2
        exit 1
    fi
    cp "$home/record" "$record"
    case "$output" in
        *"$2"*) echo "$2" ;;
        *) printf '%s\n' "new-app: the engine did not say: $2" "$output" >&2; exit 1 ;;
    esac
}
grep -v '"event":"passed","phase":"test"' "$home/record" > "$record"
broken "test taken out" "is out of order: the run is at \`test\`"
sed 's/a comment came after it/nothing came after it/' "$home/record" > "$record"
broken "a line edited" "is not what the engine wrote there"
"$ignibyte" wf status

# Phase 6's exit: two pages built by hand go in as drafts, with no run open, and
# come out as the app's, rebuilt, stamped and alike. The skills `vibe-page` and
# `vibe-intake` give these steps.
for skill in .claude/skills/vibe-page .claude/skills/vibe-intake .agents/skills/vibe-page .agents/skills/vibe-intake; do
    git ls-files --error-unmatch "$skill/SKILL.md"
done
for page in Pricing Activity; do
    "$ignibyte" make:vibe "$page" --from "$root/crates/vibe/golden/$page.html"
done
"$ignibyte" vibe check
git add vibe
asked 0 "" "$with" Bash '{"command": "git commit -m drafts"}'
saved "Two pages, as drafts"
"$ignibyte" wf wall
"$ignibyte" wf start take-drafts
agent codex learn "--for 'a visitor compares the plans' capability:compare-plans page:pricing page:activity recipe:make:page"
agent codex call "$(printf '%q ' ignibyte make:capability compare-plans --about "Say what each plan costs, and what the team did." \
    --actor anyone --use page:pricing --use page:activity \
    --starts /pricing --step "open what the team did" --outcome "it is titled Activity")"
agent codex call "$(printf '%q ' ignibyte make:spec take-drafts --intent "A visitor compares the plans." --capability compare-plans \
    --recipe "make:page Pricing --vibe" --recipe "make:page Activity --vibe" "${answers[@]}")"
"$ignibyte" wf pass
"$ignibyte" make:page Pricing --vibe --access anyone
"$ignibyte" make:page Activity --vibe --access anyone
prove compare-plans compare-plans "await page.goto('/pricing');" "await page.goto('/activity');" \
    "await expect(page.getByRole('heading', { level: 1, name: 'Activity' })).toBeVisible();"
npx --no-install vp check --fix >/dev/null
cargo build --quiet
"$ignibyte" surface
grep '^vibe = "sha256:' pages/pricing.page.toml pages/activity.page.toml
"$ignibyte" vibe likeness
# The draft was drawn light, and has two colors no one held to a rule.
faulty "a draft's pale green behind white words" "activity as a guest, a user with no role, clerk (light and dark): [color-contrast]"
faulty "a draft's white box on a dark page" "activity as a guest, a user with no role, clerk (dark): [color-contrast]"
sed -i.bak 's/bg-emerald-600/bg-emerald-800/' resources/views/components/app/initials.html
sed -i.bak -e 's/bg-gray-100/bg-base-200/' -e 's/bg-white/bg-base-100/' -e 's/text-gray-600/text-base-content/' \
    resources/views/components/app/filter.html
rm resources/views/components/app/initials.html.bak resources/views/components/app/filter.html.bak
"$ignibyte" vibe likeness
sed -i.bak 's/columns = 3/columns = 2/' pages/pricing.page.toml
rm pages/pricing.page.toml.bak
"$ignibyte" regenerate
held "a page that is not like its draft" "check:likeness is red"
"$ignibyte" make:page Pricing --vibe
explained docs/plans.md "What each plan costs" "A visitor compares the plans at /pricing, and /activity says what the team did."
"$ignibyte" wf pass
"$ignibyte" wf pass
"$ignibyte" wf pass
"$ignibyte" wf pass
saved "Say what each plan costs"
"$ignibyte" wf wall --since HEAD~1

# The wiki's revision and a guide, in a copy of the app that is of this journey alone: an app
# that has a revision keeps it current, and what follows here changes this one with no run.
# Both have one build folder, where each is a package of its own path.
echo "=== a guide, from what the tests showed, and a review ==="
cp -a . "$home/guided"
(
    cd "$home/guided"
    "$ignibyte" wf start tell-plans
    agent claude learn "--for 'a visitor reads how to compare the plans' capability:compare-plans page:pricing page:activity guide:ComparePlans recipe:make:guide"
    agent claude call "$(printf '%q ' ignibyte make:spec tell-plans --intent "A visitor reads how to compare the plans." \
        --capability compare-plans --recipe "make:guide ComparePlans" --review "${answers[@]}")"
    "$ignibyte" wf pass
    "$ignibyte" make:guide ComparePlans --about "How a visitor compares the plans." --for user --capability compare-plans
    cargo build --quiet
    "$ignibyte" surface
    "$ignibyte" wiki record docs/guides/compare_plans.md
    "$ignibyte" wf pass
    "$ignibyte" wf pass
    held "a guide that no revision stands behind" "missing docs/wiki/revision.jsonl"
    "$ignibyte" wiki revise
    grep -F '1. open what the team did' docs/guides/compare_plans.md
    "$ignibyte" wf pass
    # Somebody else is to look. Here a script stands for them, and says so.
    held "a change nobody was asked to look at" "nobody was asked"
    request=$("$ignibyte" wf review ask | sed -n '1s/.* //p')
    asked 2 "never by the agent" "$with" Bash "{\"command\": \"ignibyte wf review accept $request --by me --because ok\"}"
    "$ignibyte" wf review accept "$request" --by "the gate" --because "it shows how a decision is kept" --scripted
    "$ignibyte" wf pass
    saved "Say how the plans are compared"
    "$ignibyte" wf wall --since HEAD~1
    "$ignibyte" check
    # A counted file that no test has seen since is behind the revision, and `check` says so.
    printf '\n// Looked at once more.\n' >> tests/product/compare-plans/compare-plans.spec.ts
    if output=$("$ignibyte" wiki revise --check 2>&1); then
        echo "new-app: a revision was current for a tree no test has seen" >&2
        exit 1
    fi
    printf '%s\n' "$output" | grep -F 'unobserved'
)
# The original's own program again, where the copy's was.
cargo build --quiet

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

# The app's own look: handed over as it is, restyled, and still what every page
# stands on.
echo "=== the look is the app's ==="
"$ignibyte" look own | tail -1
for file in resources/views/components/ui/button.html resources/views/components/ui/logo.html resources/css/ignibyte.css; do
    if grep -q '@generated' "$file"; then
        echo "new-app: $file is still Ignibyte's" >&2
        exit 1
    fi
done
sed -i.bak 's/"w-fit"/"w-fit rounded-none"/' resources/views/components/ui/button.html
# The light page's alone: it comes first in the file.
python3 - <<'PY'
import re
path = "resources/css/ignibyte.css"
text = open(path).read()
open(path, "w").write(re.sub(r"(?m)^    --color-primary: .*", "    --color-primary: oklch(0.4 0.15 250);", text, count=1))
PY
rm resources/views/components/ui/button.html.bak
explained docs/look.md "The look" "The shop draws its own components: its buttons have square corners, and its light page is blue."
"$ignibyte" check

# unfit <what> <file> <from> <to> <want> [<command>]: `ignibyte check`, or the
# command named, is red and says <want>, with <from> made <to> in a file of the
# app's look.
unfit() {
    echo "=== planted: $1 ==="
    cp "$2" "$home/kept"
    python3 - "$2" "$3" "$4" <<'PY'
import sys
path, before, after = sys.argv[1:]
text = open(path).read()
if text.count(before) != 1:
    sys.exit(f"{path} holds {before!r} {text.count(before)} times, not once")
open(path, "w").write(text.replace(before, after))
PY
    if output=$("$ignibyte" "${6:-check}" 2>&1); then
        echo "new-app: the ${6:-check} passed $1" >&2
        exit 1
    fi
    cp "$home/kept" "$2"
    case "$output" in
        *"$5"*) printf '%s\n' "$output" | grep -F -m 1 -- "$5" ;;
        *) printf '%s\n' "new-app: the check did not say: $5" "$output" >&2; exit 1 ;;
    esac
}
unfit "a component short of a prop" resources/views/components/ui/page-header.html \
    "@prop about: text = \"\" -- A line under it: what the page is for.
" "" "has no prop \`about\`"
unfit "a layout short of a region" resources/views/layouts/app.html \
    "data-region=\"footer\"" "" "regionless resources/views/layouts/app.html"
unfit "a page no one can read" resources/css/ignibyte.css \
    "    --color-base-content: oklch(0.25 0.025 262);" "    --color-base-content: oklch(0.8 0.025 262);" \
    "(light): [color-contrast]" audit
unfit "a field with no label" resources/views/components/ui/field-frame.html \
    "<label for=\"{{ id }}\" class=\"font-medium\">{{ label }}{% if" "<label class=\"font-medium\">{{ label }}{% if" "(light and dark): [label]" audit
unfit "a region drawn twice" resources/views/layouts/app.html \
    "{{ self.region_footer() }}
</div>" "{{ self.region_footer() }}
{{ self.region_footer() }}
</div>" "the region \`footer\` is there 2 times" audit

# Who may open a page, broken both ways at once: the staff page given to every user, and
# the till refused to the clerk it is for, who would show it refused to anyone else.
echo "=== planted: a page given to whom it is not for, and one refused to whom it is ==="
cp src/routes/pages.rs "$home/pages.rs"
cp src/http/handlers/till.rs "$home/till.rs"
python3 - <<'PY'
import sys
plants = [
    ("src/routes/pages.rs",
     "        route.middleware(only(&[Role::Clerk])).group(|route| {\n            route.get(\"/staff\"",
     "        route.middleware(Authenticate).group(|route| {\n            route.get(\"/staff\""),
    ("src/http/handlers/till.rs",
     "pub async fn show() -> Drawn {\n    page(TillPage {})\n}",
     "pub async fn show() -> laravel::Result<Drawn> {\n    laravel::abort_unless(false, 403)?;\n\n    Ok(page(TillPage {}))\n}"),
]
for path, before, after in plants:
    text = open(path).read()
    if text.count(before) != 1:
        sys.exit(f"{path} holds {before!r} {text.count(before)} times, not once")
    open(path, "w").write(text.replace(before, after))
PY
if output=$("$ignibyte" audit 2>&1); then
    echo "new-app: the audit passed pages open to the wrong users" >&2
    exit 1
fi
cp "$home/pages.rs" src/routes/pages.rs
cp "$home/till.rs" src/http/handlers/till.rs
for want in \
    "staff as a user with no role: \`/staff\` answered 200 with the page \`staff\`, not 403 with the page \`error\`" \
    "till as clerk (light and dark): \`/till\` answered 403 with the page \`error\`, not 200 with the page \`till\`" \
    "till as a user with no role: \`/till\` answered 403 with the page \`error\`, which shows nothing"; do
    case "$output" in
        *"$want"*) echo "$want" ;;
        *) printf '%s\n' "new-app: the audit did not say: $want" "$output" >&2; exit 1 ;;
    esac
done

# The counter's alter migration, on rows put in before it (TICKET-084). The rows'
# `created_at` are out of the order of their ids, so the numbers follow `by`.
"$ignibyte" make:entity Batch --field label:string:40
# A table so long that its times' guards are named alike until past what PostgreSQL keeps of
# a name: two made with it, on a row put in, and one added after (TICKET-117).
slots=regional_distribution_center_delivery_appointment_windows
"$ignibyte" make:entity Slot --table "$slots" --field morning_starts:time --field morning_ends:time
cargo build --quiet
shop="$CARGO_TARGET_DIR/debug/shop"
DATABASE_URL=$SCENARIO_DATABASE_URL "$shop" migrate >/dev/null
query() {
    bash "$root/bin/db.sh" psql -d ignibyte_new_app -Atc "$1"
}
query "insert into batches (label, created_at, updated_at) values
    ('third', '2026-01-03 09:00:00+00', now()),
    ('first', '2026-01-01 09:00:00+00', now()),
    ('second', '2026-01-02 09:00:00+00', now())" >/dev/null
query "insert into $slots (morning_starts, morning_ends, created_at, updated_at)
    values ('00:00', '23:59', now(), now())" >/dev/null
printf '%s\n' 'morning_ends_early = { type = "time", default = "11:30" }' >>entities/slot.entity.toml
printf '%s\n' 'number = { type = "string", counter = { from = 1, prefix = "B-", digits = 3, by = "created_at" } }' \
    >>entities/batch.entity.toml
"$ignibyte" regenerate >/dev/null
"$ignibyte" regenerate --check
cargo build --quiet
DATABASE_URL=$SCENARIO_DATABASE_URL "$shop" migrate >/dev/null
query "insert into batches (label, created_at, updated_at) values ('fourth', now(), now())" >/dev/null
query "delete from batches where label = 'fourth'" >/dev/null
query "insert into batches (label, created_at, updated_at) values ('fifth', now(), now())" >/dev/null
numbered=$(query "select string_agg(label || '=' || number, ' ' order by id) from batches")
if [[ "$numbered" != "third=B-003 first=B-001 second=B-002 fifth=B-005" ]]; then
    echo "new-app: a counter added to rows numbered them so: $numbered" >&2
    exit 1
fi
echo "new-app: a counter added to rows: $numbered"
guards=$(query "select conname from pg_constraint where conrelid = '$slots'::regclass and contype = 'c' order by 1")
if [[ $(sort -u <<<"$guards" | wc -l) != 3 ]]; then
    printf '%s\n' "new-app: three guards were wanted on $slots:" "$guards" >&2
    exit 1
fi
for column in morning_starts morning_ends morning_ends_early; do
    for time in 09:30:15 09:30:00.5 24:00; do
        if output=$(query "update $slots set $column = '$time'" 2>&1); then
            echo "new-app: $column took $time" >&2
            exit 1
        fi
        case "$output" in
            *"violates check constraint"*_minute*) ;;
            *) printf '%s\n' "new-app: $column refused $time otherwise:" "$output" >&2; exit 1 ;;
        esac
    done
done
kept=$(query "select morning_starts, morning_ends, morning_ends_early from $slots")
if [[ "$kept" != "00:00:00|23:59:00|11:30:00" ]]; then
    echo "new-app: a row of $slots is not as it was put in: $kept" >&2
    exit 1
fi
printf '%s\n' "new-app: each time of a long table has its own guard:" "$guards"

echo "new-app: an app made, grown, told and checked; an untold route, a deleted capability, a run worked whole and its faults held, a recorded app answered by its own release, two drafts taken in, a hand-written model and service refused, a look taken, restyled and audited as each identity, a page open to the wrong users refused, a counter added to rows"
