# OpenRage MCP server

Binary: `openrage-mcp` (package `tools/openrage-mcp`).

## Run

```bash
cargo run -p openrage-mcp -- --orkb orkb
```

Stdio JSON-RPC (one request JSON per line). Tools are read-only ORKB queries.

## Cursor

See `book/src/agents.md` for `mcp.json` snippet.

## Safety

No filesystem browse, no shell, no network. Inputs length-bounded. YAML is data only.
