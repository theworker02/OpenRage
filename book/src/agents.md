# AI agent usage

MCP server (`openrage-mcp`) exposes read-only ORKB tools over stdio.

Cursor example (`mcp.json`):

```json
{
  "mcpServers": {
    "openrage": {
      "command": "cargo",
      "args": ["run", "-p", "openrage-mcp", "--", "--orkb", "orkb"]
    }
  }
}
```

See `AGENTS.md`.
