# Running tasks

What runs by itself, and how to see it held.

Each part between a line `begin ignibyte guide` and the line that ends it is written by `ignibyte wiki revise`. Every other line is yours.

<!-- begin ignibyte guide send-digest sha256:f8e97cbf2b555c1beb3400b9ddaabe2735a13fdda8a78653b4d623fac6dc193e of sha256:0973171cb8faaebfd14878ccfe0a2e0f3cc9caba1285256d2098506a5ccc9bf3 -->
## Mail each user what is left

Who does it: system.

### Send digest

<!-- example send-digest/send-digest sha256:a61332737cfc3cf719d7b2213d772c8d2afca847f865ff79d22f7b1afc8af507 -->

What is then true: the user has a mail naming the task.

### What to run

```bash
cargo run --quiet -- digests:send
ignibyte scenarios send-digest
ignibyte wiki revise --check
```
<!-- end ignibyte guide -->

<!-- begin ignibyte guide finish-task sha256:a57fe3854307d6f4f8de6f6ca75ce8ac9ef37c7ce81b270111fc1169bb8febb9 of sha256:0973171cb8faaebfd14878ccfe0a2e0f3cc9caba1285256d2098506a5ccc9bf3 -->
## Take a task off the list

Who does it: user.

### From the list

<!-- example finish-task/from-the-list sha256:9f21c5e4c2dddabe258a8115befa322178a72e04127fb40fe5c215ae5e820067 -->

What is then true: the task is no longer listed.

The rule it shows: A user sees and changes only their own tasks.
It is told at `product/rules/own-tasks.toml:1-3`.

The rule it shows: A priority is a whole number from 1 to 5.
It is told at `product/rules/priority-is-bounded.toml:1-3`.

### What to run

```bash
ignibyte scenarios finish-task
ignibyte wiki revise --check
```
<!-- end ignibyte guide -->

## Who this is for

<!-- explains
guides/running_tasks.guide.toml git:69d9ce1774002b73be39598e56f082323b2fdd3c
-->

Say here who reads this guide, and what they should know first.
