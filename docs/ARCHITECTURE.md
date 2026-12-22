# Architecture

Ricochet is three crates in one Cargo workspace.

```text
crates/
├── ricochet-core   everything that isn't UI
├── ricochet-app    the desktop app (GPUI)
└── ricochet-cli    `rico`, the command line
```

The app and the CLI both sit on `ricochet-core`, so a request behaves the same in both.

## ricochet-core

| Module | What it does |
| --- | --- |
| `model` | `Request`, `KeyValue` (headers and params), `Response`. Query params are read from and written back to the URL. |
| `httpfile` | Parses and writes `.http` files: `# @name`, `# @description`, `# @expect` checks, `# @set` saved values, `# @off` headers, `###` separators, `@name = value` file variables, multi-line query strings. Writing a file keeps any other requests and variables in it. |
| `env` | Environments (`KEY=value` files), the layering of `global`, `<env>` and their `.local` files, and `{{variable}}` substitution, including `{{$uuid}}`, `{{$timestamp}}`, `{{$isoTimestamp}}` and `{{$randomInt}}`. |
| `exec` | Sends a request with [ureq](https://github.com/algesten/ureq) (rustls, gzip, redirects, system proxy settings). A request never goes out with an unfilled `{{variable}}`. |
| `curl` | Turns a curl command into a request (`-X`, `-H`, `-d` and its variants, `--json`, `-u`, `-G`, `-A`, `-b`, …) and back. |
| `checks` | Response checks (`status == 200`, `$.items.length > 0`, `header content-type contains json`, …) with a small JSON path reader (`.key`, `["key"]`, `[n]`, `[-1]`, `.length`), and values saved from responses with `set`, kept per environment in `.ricochet/saved/`. |
| `runner` | Sends a list of requests in order, runs their checks and passes saved values along. Used by the app's runner and `rico run`. |
| `import` | Reads Postman collections (v2.0, v2.1) and environments, and OpenAPI 3 and Swagger 2 specs (JSON or YAML), and writes them as `.http` files and environment values without overwriting existing ones. |
| `snippets` | Code for a request in curl, JavaScript (fetch), Python (requests), Go (net/http) and HTTPie. |
| `workspace` | A folder of requests: `ricochet.toml`, the sidebar tree, create, rename, duplicate and delete. |
| `sync` | Team sharing. Runs the `git` command you already have: status, fetch, incoming commits, pull with `--rebase --autostash`, commit, push, clone, remotes, and "who last changed this file". |
| `history` | Sent requests in `.ricochet/history.jsonl`, which is git-ignored. |

### Why the git command, not a Git library

Running `git` means Ricochet uses whatever sign-in already works on your machine (SSH keys, the macOS
keychain, Git Credential Manager on Windows, `gh auth`) and never stores a token itself. It also behaves exactly
like Git does for you in a terminal, hooks and config included.

### How live sync works

1. Every few seconds (`sync.interval_secs`, 10 by default) the app runs `git fetch` in the background.
2. If the remote has commits you don't have, they show under **New from your team**.
3. With auto-pull on (the default), Ricochet pulls them with `git pull --rebase --autostash`, so your uncommitted edits are set aside and put back.
4. Open tabs whose files changed are reloaded, unless you have unsaved edits in them; then the tab shows a banner and you choose.
5. If a rebase conflicts, Ricochet aborts it and restores your stash, so the folder is never left half-merged, and tells you which files clashed.

Sharing is `git add -A`, `git commit`, then the same pull, then `git push` (with `-u origin HEAD` the first time).

## ricochet-app

Built on [GPUI](https://gpui.rs) 0.2, the UI framework behind the Zed editor.

| File | What it does |
| --- | --- |
| `main.rs` | Opens the window, registers icons and key bindings. |
| `app.rs` | App state and actions: workspace, tabs, editors, sending, saving, environments, toasts and the sync loop. Slow work (HTTP, Git) runs on GPUI's background executor. |
| `view.rs` | Everything you see: top bar, sidebar (requests, team, history), tabs, request editor (params, headers, body, checks, notes), response viewer (body, headers, check results, code), the runner, menus and dialogs. |
| `text_input.rs` | One text component for the URL bar, header fields, body editor and response viewer. It handles IME input, selection, undo, `{{variable}}` and JSON colouring, and lays out only the visible lines so large responses stay smooth. |
| `theme.rs` | The six themes. |
| `assets.rs` | Ricochet's own icons, drawn as SVG and compiled into the binary. |
| `state.rs` | Settings kept between launches (theme, layout, recent workspaces, chosen environment). |

## ricochet-cli

A thin layer over the core: `init`, `ls`, `send`, `run` (with `--junit`), `code`, `curl`, `import`, `forget`, `envs`, `status` and `sync`. It finds
the workspace by walking up from the current folder to a `ricochet.toml`, or takes `-w`.

## Tests

`cargo test --workspace` covers the file format, checks and JSON paths, Postman and OpenAPI import, code snippets, curl import and export, variables and environments, workspace
operations, sending to a local test server (including a run that passes a saved token along), and a two-teammate sync through a local bare repository, including
a conflict.
