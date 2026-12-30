# A complete engine that is nobody's

`history.stream` is a small Git history, as `git fast-import` reads it. Its commit ids are the
same wherever it is read. `profile.toml` pins `first` and names no absent input, and
`golden.json` is its manifest. Each other branch is `first` with one thing changed:

| Branch | What changed |
|---|---|
| `same` | nothing: another commit of the same tree |
| `helper` | `deep.ts`, which one case reaches through `shared.ts` alone |
| `every` | `scenario.ts`, which every case imports |
| `case`, `runner`, `rest`, `lock` | the case `remove`, the runner, a file of no group, the lock |
| `package` | `remove` imports a package no lock holds |
| `more`, `fewer` | a fourth case, and `remove` gone |
| `missing`, `computed`, `required` | `remove` imports a file that is not there, by `import(…)`, by `require(…)` |
| `wrapped`, `templated` | `remove` has `(require)(…)`, and an `import(…)` in a template |
| `either`, `endless` | `remove` has a `/` that may divide or begin a pattern, with an import after it, and a string with no end |
| `divided` | `remove` divides, and has a pattern with quotes in it: both are plain, and it is frozen |
| `empty` | no case is left |
| `dropped`, `longer`, `newer` | the lock names the package no more, or a longer name alone; the toolchain is another |

`../compare/<name>.txt` is the exit code and the words of `ignibyte-parity compare`, for each
branch that can be frozen and for what is unknown. `../refused/` holds the edits of the two
files here that are refused, each with its words, and `breaks.toml`: four more commits after
`first`, whose line ends are written as escapes.

| Commit | Id |
|---|---|
| `case` | `1fa742374ac8c21873c23e2f8a7fbec6aa4627f6` |
| `computed` | `e0f43d54b0c6780a986dba212c1948a945e3c7e2` |
| `divided` | `67ab95854f835d62b58e8d98d33b2a30ee5f021f` |
| `dropped` | `219a7c853a75c58caa9cf666d052b0db5da19043` |
| `either` | `a4212a9a84974c625bc0ea4aafaff02622c25320` |
| `empty` | `d81cb9842139a07769d2d219363948be5ae3ba08` |
| `endless` | `6ad518a4109200eed057fd052b778a6d2ff122f7` |
| `every` | `628af6745743b5ce901ca1532abe16db789d0f21` |
| `fewer` | `0a13059972454ee478b07e190a7813484694597e` |
| `first` | `8b26c2fad182d4e69381f806787c8df4d38b4b60` |
| `helper` | `1d12c56ffc7687cea0b828a744ca99e5854bbfa5` |
| `lock` | `5e642e680217934e597a9f255e1814e80a1248a4` |
| `longer` | `cae1527767966eb81706899584e45a24b2840515` |
| `missing` | `a1b13efa2b7ffc3aebbbd07a5182bbb193aa4e3f` |
| `more` | `c2b70517c1b1f680fe0446ec9aff7c8a93005992` |
| `newer` | `9154cb42c9d91bf94611f83887cb6aaea1fb5f6d` |
| `package` | `af2889646b74bd326845da80cf61e580986a0a92` |
| `required` | `3ab7bc0d570f8665c6821c5a51f2450a78326d35` |
| `rest` | `cee1d6fd95197ea06e3f5059fb09653996ad3fbb` |
| `runner` | `dfa1f1b49707af2642e7a1b528dec0adb4aeef00` |
| `same` | `32a77fbd162e508900b5a33897f7b340b7ebf0c6` |
| `templated` | `e70068b6ce3c42334a1567ece500db7b3a7d260a` |
| `wrapped` | `08792ac2cc5bc8f2c0134640f3c609ebcba29ca4` |
