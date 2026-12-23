<p align="center">
  <img src="docs/media/banner.svg" alt="Ricochet: the fast, native API client your team shares through GitHub" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Dipendra-creator/ricochet/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Dipendra-creator/ricochet?style=flat-square&color=ff7a1a&label=release"></a>
  <a href="https://github.com/Dipendra-creator/ricochet/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Dipendra-creator/ricochet/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-555?style=flat-square">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
  <a href="https://3450714448737.gumroad.com/l/ognukp"><img alt="Get it on Gumroad" src="https://img.shields.io/badge/get%20it%20on-Gumroad-ff90e8?style=flat-square&logo=gumroad&logoColor=white"></a>
</p>

<p align="center">
  <b>Send requests, see responses, share them with your team. No account, no cloud, no Electron.</b><br>
  Every request is a plain <code>.http</code> file in a folder. Put the folder on GitHub and Ricochet keeps<br>
  everyone's copy in step: a teammate saves a request, and a few seconds later it's in your sidebar.
</p>

<p align="center">
  <a href="#install"><b>Install</b></a> ·
  <a href="#how-it-works"><b>How it works</b></a> ·
  <a href="#team-sharing-through-github"><b>Team sharing</b></a> ·
  <a href="#features"><b>Features</b></a> ·
  <a href="#checks-and-saved-values"><b>Checks</b></a> ·
  <a href="#the-http-file-format"><b>File format</b></a> ·
  <a href="#rico-the-command-line"><b>Command line</b></a> ·
  <a href="docs/ARCHITECTURE.md"><b>Architecture</b></a>
</p>

<p align="center">
  <img src="docs/media/screenshot-main.png" alt="Ricochet sending a POST request with a JSON body; the response shows 201 Created and 4 of 4 checks passing" width="100%">
</p>

---

## Why Ricochet?

Most API clients keep your collections in their own cloud and want everyone on the team to sign up, sign in and
pay per seat before you can share a single request. The desktop apps are usually a web page in a wrapper, so they
take a while to open and hold on to a lot of memory.

Ricochet takes a different route:

- **Your requests are files.** One request is one small `.http` file. You can read it, diff it, grep it and review it in a pull request.
- **GitHub is the sync server.** Your team already has one. Ricochet uses the `git` you have installed, with the sign-in you already use.
- **It's native.** Built in Rust on [GPUI](https://gpui.rs), the GPU-accelerated UI framework behind the Zed editor, like [Dockyard](https://github.com/Dipendra-creator/dockyard) and [RetroHub](https://github.com/Dipendra-creator/retrohub).

## How it works

<p align="center">
  <img src="docs/media/user-flow.svg" alt="Four steps: open a workspace, send a request, save it as a .http file, share it with your team" width="100%">
</p>

<p align="center">
  <img src="docs/media/request-flow.svg" alt="Pressing Send: the request file, variables filled in from the environment, the HTTP call, and the formatted response" width="100%">
</p>

## Team sharing through GitHub

<p align="center">
  <img src="docs/media/team-sync.svg" alt="You save and share a request; it goes to the GitHub repo and appears in Asha's Ricochet a few seconds later, and her change comes back the same way" width="100%">
</p>

1. Make an empty repo on GitHub (private is fine).
2. In Ricochet, open the **Team** tab, paste the repo's URL and press **Connect and share**.
3. Teammates choose **Join your team** on the welcome screen (or in the workspace menu) and paste the same URL.

From then on:

- Ricochet checks the repo every few seconds. When a teammate shares a change, it's pulled in on its own, the request updates in your open tab, and a note tells you who changed what.
- **Share with team** saves your open edits, commits them and pushes. Turn on *Share every save right away* if you'd rather not press anything.
- Your unsaved edits are never overwritten. If a teammate changes a request you're editing, Ricochet tells you and lets you pick theirs or keep yours.
- If two people change the same request at once, nothing is half-merged: your version stays, Ricochet names the file, and you merge it by hand for now.
- Each request header shows who last changed it and when, and the **Team** tab lists recent activity.

Sharing works with any Git host (GitHub, GitLab, Bitbucket, your own server), because Ricochet just runs `git`.

<p align="center">
  <img src="docs/media/screenshot-team.png" alt="The Team tab: live status, your unshared change, a teammate's change that just arrived and the recent activity feed" width="100%">
</p>

## Features

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/media/icons/team.svg" width="44" alt=""><br>
      <b>Live team sync</b><br>
      <sub>Teammates' changes arrive within seconds. Who changed what is on every request and in the activity feed.</sub>
    </td>
    <td width="33%" valign="top">
      <img src="docs/media/icons/file.svg" width="44" alt=""><br>
      <b>Plain .http files</b><br>
      <sub>The format VS Code's REST Client and JetBrains' HTTP Client use, so your existing request files open in Ricochet.</sub>
    </td>
    <td width="33%" valign="top">
      <img src="docs/media/icons/lock.svg" width="44" alt=""><br>
      <b>Secrets stay local</b><br>
      <sub>Shared variables live in <code>dev.env</code>; your real tokens go in <code>dev.local.env</code>, which Git ignores.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/media/icons/import.svg" width="44" alt=""><br>
      <b>Import anything</b><br>
      <sub>Postman collections and environments, OpenAPI and Swagger specs, or a curl command pasted into the URL bar.</sub>
    </td>
    <td valign="top">
      <img src="docs/media/icons/braces.svg" width="44" alt=""><br>
      <b>Made for JSON</b><br>
      <sub>Coloured request and response bodies, one-click formatting, smooth scrolling through multi-megabyte responses.</sub>
    </td>
    <td valign="top">
      <img src="docs/media/icons/terminal.svg" width="44" alt=""><br>
      <b>Checks and a runner</b><br>
      <sub>Write <code>status == 201</code> or <code>$.id exists</code> under a request, run a whole folder, and get JUnit for CI from <code>rico</code>.</sub>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="docs/media/icons/palette.svg" width="44" alt=""><br>
      <b>Six themes</b><br>
      <sub>Ember, Midnight, Forest, Nebula, Daylight and Paper. Stacked or side-by-side layout.</sub>
    </td>
    <td valign="top">
      <img src="docs/media/icons/history.svg" width="44" alt=""><br>
      <b>Chained requests</b><br>
      <sub><code>set token = $.access_token</code> saves a value from one response, and every later request can use <code>{{token}}</code>.</sub>
    </td>
    <td valign="top">
      <img src="docs/media/icons/fast.svg" width="44" alt=""><br>
      <b>Native and light</b><br>
      <sub>One Rust binary, drawn on the GPU. No browser engine, no runtime to install, no account.</sub>
    </td>
  </tr>
</table>

Also in the box: code for any request in curl, JavaScript, Python, Go or HTTPie, a local history of every
request you send with status and timing, query params that stay in step with the URL, headers you can switch off without deleting,
quick-add headers (JSON, Bearer token), dynamic values (`{{$uuid}}`, `{{$timestamp}}`, `{{$isoTimestamp}}`,
`{{$randomInt}}`), a warning before you send a request with a variable that has no value, notes on each request
for your team, tabs, a filterable sidebar with folders, and keyboard shortcuts for everything you do often.

## Checks and saved values

<p align="center">
  <img src="docs/media/chaining.svg" alt="Get access token returns a token; three checks pass; set token = $.access_token saves it; Create payment sends it as Bearer {{token}}" width="100%">
</p>

Open a request's **Checks** tab and write what a good response looks like, one check per line. Ricochet runs them
after every send and shows each one passing or failing, with what the response actually had. Lines that start
with `set` save a value from the response, so a login request can hand its token to every request after it.

```text
status == 201
time < 500
$.status == succeeded
$.items.length > 0
$.data[0].email contains @
header content-type contains json
$.error !exists
set paymentId = $.id
```

- **Targets:** `status`, `time` (ms), `size` (bytes), `body`, `header <Name>`, or a JSON path such as `$.data[0].id`, `$["odd key"]`, `$.items[-1]` or `$.items.length`.
- **Operators:** `==`, `!=`, `>`, `>=`, `<`, `<=`, `contains`, `!contains`, `exists`, `!exists`. Values can use `{{variables}}`.
- **Saved values** are kept on your computer only (in `.ricochet/saved/`, per environment) and win over environment values. The **Variables** window lists them and has a **Clear** button; `rico forget` does the same.

<p align="center">
  <img src="docs/media/screenshot-checks.png" alt="The Checks tab on Create payment: three checks pass, $.amount == 49900 fails with got 59900, and paymentId is saved for later requests" width="100%">
</p>

### Run a folder

<p align="center">
  <img src="docs/media/runner.svg" alt="The runner sends six requests in order and ticks each one; the same run in a terminal prints PASS and FAIL lines and exits with code 1" width="100%">
</p>

Right-click a folder and choose **Run folder**, or press **Run all** under the sidebar. Requests go in sidebar order,
saved values pass from one to the next, and you get a pass or fail for each one. A request with no checks passes on
any status below 400. Click a result to open that request with its response. In a terminal or CI,
`rico run <folder> --junit report.xml` does the same and exits with code 1 if anything failed.

<p align="center">
  <img src="docs/media/screenshot-runner.png" alt="The runner window: five of six requests passed, Create payment failed on $.amount" width="100%">
</p>

### Import from Postman or OpenAPI

<p align="center">
  <img src="docs/media/import.svg" alt="A Postman collection, a Postman environment or an OpenAPI spec go through Import and come out as a folder of .http files" width="100%">
</p>

Press **Import** under the sidebar (or `rico import <file>`) and pick a Postman collection (v2.0 or v2.1), a Postman
environment, or an OpenAPI 3 or Swagger 2 spec in JSON or YAML. Ricochet writes a folder of `.http` files:

- **Postman:** folders, headers, Bearer, API key and Basic auth, raw, form and GraphQL bodies, and collection variables.
- **OpenAPI:** one folder per tag, `{param}` paths as `{{param}}`, required query parameters (with the spec's example when it has one), example JSON bodies built from schemas, a `status == 2xx` check on each request, and `baseUrl` from `servers`.
- Variables are added to your environments, and values you already have are never overwritten.

## The .http file format

<p align="center">
  <img src="docs/media/http-file.svg" alt="An annotated .http file: name and notes, method and URL, headers, and body" width="100%">
</p>

```http
# @name Create payment
# @description Charges a customer once
# @expect status == 201
# @set paymentId = $.id
POST {{baseUrl}}/v1/payments
Content-Type: application/json
Authorization: Bearer {{token}}
# @off X-Debug: 1

{
  "amount": 49900,
  "customer": "{{customerId}}"
}
```

- The first line that looks like `METHOD URL` is the request. A bare URL means `GET`.
- `# @expect` lines are checks and `# @set` lines save values, as above. Other tools that read `.http` files treat them as comments.
- Header lines follow it; `# @off` keeps a header in the file without sending it.
- Everything after the first blank line is the body, sent exactly as written.
- Ricochet writes one request per file, which keeps diffs small and merge conflicts rare. It also reads files with several requests separated by `###` lines (for now Ricochet uses the first one), and `@name = value` variables at the top of a file, which act as defaults that environments can override.

A workspace is just a folder:

```text
payments-api/
├── ricochet.toml            name, default environment, sync settings
├── .gitignore               *.local.env and .ricochet/ stay off GitHub
├── environments/
│   ├── dev.env              shared with the team
│   ├── dev.local.env        your secrets (git-ignored)
│   └── prod.env
├── customers/
│   ├── list-customers.http
│   └── create-customer.http
└── payments/
    └── create-payment.http
```

## Variables and environments

<p align="center">
  <img src="docs/media/environments.svg" alt="global.env, dev.env and dev.local.env stack up; the private layer supplies the real token" width="100%">
</p>

Use `{{name}}` anywhere: URL, headers or body. Values come from the environment picked in the top bar, layered in
this order (later wins): `global.env`, `global.local.env`, `<env>.env`, `<env>.local.env`, then values saved from responses with `set`. Keep placeholder
values like `token=CHANGE_ME` in the shared file and put the real ones in the `.local.env` file, which Ricochet's
**Variables** window edits side by side.

## `rico`, the command line

The same workspace runs from a terminal, which makes it easy to smoke-test an API in CI.

```console
$ rico init payments-api              # new workspace with examples
$ rico -w payments-api ls             # list requests
$ rico send "Create payment"          # by name or by path (payments/create-payment)
POST http://localhost:8080/v1/payments  201 Created  42 ms  248 B
{
  "id": "pay_8d4c7ca33d",
  "status": "succeeded",
  ...
}
$ rico run payments --env dev         # every request in a folder, with checks; exit 1 on any failure
FAIL  POST    Create payment            201 Created  41 ms  248 B
      ✓ status == 201
      ✗ $.amount == 49900  got 59900
      saved paymentId = pay_c6589a8894
PASS  POST    Refund payment            201 Created  41 ms  195 B

1 of 2 passed  ·  1 failed  ·  82 ms
$ rico run --junit report.xml         # the whole workspace, with a JUnit report for CI
$ rico code "Create payment" -l python  # code in curl, javascript, python, go or httpie
$ rico curl "Create payment"          # print as a curl command, variables filled in
$ rico import postman_collection.json # Postman collection or environment, OpenAPI or Swagger
$ rico import "curl https://api.example.com/v1/me -H 'Accept: application/json'"
$ rico status                         # what you haven't shared, what's new from the team
$ rico sync -m "Add refund request"   # commit, pull, push
$ rico forget                         # clear values saved from responses
```

<details>
<summary>Use it in GitHub Actions</summary>

```yaml
- name: Smoke-test the API
  run: rico run smoke --env staging --junit rico-report.xml
  env:
    NO_COLOR: "1"
```

The JUnit file works with any test-report action, so each request shows up as a test.

Put CI secrets in `environments/staging.local.env` in a step before this one (for example from `${{ secrets.API_TOKEN }}`).
</details>

## Themes

<p align="center">
  <img src="docs/media/themes.png" alt="The same screen in Ember, Midnight, Forest, Nebula, Daylight and Paper" width="100%">
</p>

Pick one from the palette button at the top right. Ember is the default.

## Keyboard shortcuts

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Send the request | <kbd>⌘</kbd> <kbd>Enter</kbd> | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Save | <kbd>⌘</kbd> <kbd>S</kbd> | <kbd>Ctrl</kbd> <kbd>S</kbd> |
| New request | <kbd>⌘</kbd> <kbd>N</kbd> | <kbd>Ctrl</kbd> <kbd>N</kbd> |
| Close tab | <kbd>⌘</kbd> <kbd>W</kbd> | <kbd>Ctrl</kbd> <kbd>W</kbd> |
| Jump to the URL | <kbd>⌘</kbd> <kbd>L</kbd> | <kbd>Ctrl</kbd> <kbd>L</kbd> |
| Paste a curl command | <kbd>⌘</kbd> <kbd>I</kbd> | <kbd>Ctrl</kbd> <kbd>I</kbd> |
| Share with team | <kbd>⌘</kbd> <kbd>Shift</kbd> <kbd>S</kbd> | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd> |
| Open folder | <kbd>⌘</kbd> <kbd>O</kbd> | <kbd>Ctrl</kbd> <kbd>O</kbd> |
| Close menus and dialogs | <kbd>Esc</kbd> | <kbd>Esc</kbd> |

## Install

Download the build for your system from [Releases](https://github.com/Dipendra-creator/ricochet/releases/latest).
Each one has the app (`ricochet`) and the command line (`rico`).

| System | Download |
| --- | --- |
| macOS, Apple Silicon (M1 and later) | `Ricochet-macos-arm64.zip` |
| macOS, Intel | `Ricochet-macos-x64.zip` |
| Windows 10 and 11 (x64) | `Ricochet-windows-x64.zip` |
| Linux (x64) | `Ricochet-linux-x64.tar.gz` |

- **macOS:** unzip `Ricochet-macos-*.zip` and move **Ricochet.app** to Applications. The app isn't notarized yet, so the first time, right-click it and choose **Open** (or run `xattr -dr com.apple.quarantine /Applications/Ricochet.app`).
- **Windows:** unzip and run `ricochet.exe`.
- **Linux:** extract the `.tar.gz` and run `./ricochet`. It needs Vulkan and either X11 or Wayland.

You need [Git](https://git-scm.com) installed for team sharing. Everything else works without it.

### Build from source

```console
$ git clone https://github.com/Dipendra-creator/ricochet
$ cd ricochet
$ cargo run --release -p ricochet-app          # the app
$ cargo run --release -p ricochet-cli -- --help # rico
```

You need a recent stable Rust (1.88 or newer). On Linux, install the GPUI build dependencies first:

```console
$ sudo apt install pkg-config clang libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libxcb1-dev libx11-xcb-dev libvulkan-dev libfontconfig-dev libfreetype-dev libssl-dev
```

## Project layout

<p align="center">
  <img src="docs/media/architecture.svg" alt="ricochet-app and rico both use ricochet-core, which talks to your API, the files on disk and git" width="100%">
</p>

| Crate | What it does |
| --- | --- |
| [`ricochet-core`](crates/ricochet-core) | The `.http` parser and writer, environments, sending requests, checks and saved values, the runner, Postman and OpenAPI import, code snippets, workspaces and Git sync. No UI. |
| [`ricochet-app`](crates/ricochet-app) | The desktop app, built with GPUI. |
| [`ricochet-cli`](crates/ricochet-cli) | `rico`, the command line. |

More detail is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Releases

<p align="center">
  <img src="docs/media/release-flow.svg" alt="Every push and pull request runs CI on three systems; a version tag builds four downloads and publishes a release" width="100%">
</p>

- **Every push and pull request** runs formatting, Clippy and the tests on macOS, Windows and Linux ([ci.yml](.github/workflows/ci.yml)).
- **A version tag** such as `v0.2.0` builds the app and `rico` for Apple Silicon, Intel Macs, Windows and Linux and publishes them as a GitHub release ([release.yml](.github/workflows/release.yml)). You can also start it from the Actions tab with **Run workflow** and a tag name.

## Roadmap

- GraphQL and WebSocket requests
- OAuth 2.0 sign-in helper for tokens
- A side-by-side merge view when two people change the same request
- Editing every request in a multi-request file
- Signed and notarized builds
- Export to Postman and OpenAPI

## License

[MIT](LICENSE)
