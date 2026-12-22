# Changelog

## 0.2.0

- **Checks:** a Checks tab on every request. Write `status == 201`, `$.items.length > 0`, `header content-type contains json` or `time < 500`, one per line; each send shows which passed and what the response had. Stored in the `.http` file as `# @expect` lines.
- **Saved values:** `set token = $.access_token` saves a value from a response, and later requests use it as `{{token}}`. Kept on your computer per environment; the Variables window lists and clears them.
- **Runner:** Run folder (right-click) and Run all run requests in order, with live progress, pass or fail for each, and a click to open any result.
- **Import:** Postman collections and environments, and OpenAPI 3 and Swagger 2 specs in JSON or YAML, become folders of `.http` files.
- **Code:** the response's curl tab is now Code, with curl, JavaScript, Python, Go and HTTPie.
- `rico run` reports checks and saved values, prints request names, writes JUnit with `--junit`, and exits 1 on any failure. New `rico code`, `rico import <file>` and `rico forget`.

## 0.1.0

First version.

- Desktop app built with Rust and GPUI: sidebar with folders, tabs, request editor (params, headers, body, notes), response viewer (body, headers, curl), history.
- Requests are `.http` files, compatible with VS Code's REST Client and JetBrains' HTTP Client.
- Team sharing through GitHub (or any Git host): connect a repo, share with one click, teammates' changes are pulled in automatically, who-changed-what on every request.
- Environments with shared and private (`.local.env`, git-ignored) values, and dynamic variables.
- Paste a curl command into the URL bar to import it; copy any request as curl.
- Six themes, stacked or side-by-side layout, keyboard shortcuts.
- `rico` command line: `init`, `ls`, `send`, `run`, `curl`, `import`, `envs`, `status`, `sync`.
