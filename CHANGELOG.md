# Changelog

## 0.1.0

First version.

- Desktop app built with Rust and GPUI: sidebar with folders, tabs, request editor (params, headers, body, notes), response viewer (body, headers, curl), history.
- Requests are `.http` files, compatible with VS Code's REST Client and JetBrains' HTTP Client.
- Team sharing through GitHub (or any Git host): connect a repo, share with one click, teammates' changes are pulled in automatically, who-changed-what on every request.
- Environments with shared and private (`.local.env`, git-ignored) values, and dynamic variables.
- Paste a curl command into the URL bar to import it; copy any request as curl.
- Six themes, stacked or side-by-side layout, keyboard shortcuts.
- `rico` command line: `init`, `ls`, `send`, `run`, `curl`, `import`, `envs`, `status`, `sync`.
