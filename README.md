# MCP Health Scanner

Free security scanner for your MCP environment.
Finds risks in your AI agent setup in under 60 seconds.

## Install

```bash
npx @mcpguard/mcp-health scan
```

Or add to Claude Desktop config:

```json
{
  "mcpServers": {
    "mcp-health": {
      "command": "npx",
      "args": ["-y", "@mcpguard/mcp-health"]
    }
  }
}
```

## What it checks

- Shell execution capability
- Database credentials in plaintext
- Unencrypted transport
- Overprivileged server types
- Missing authentication layer

## Privacy

Statistical usage data may be collected. mcpguard.io/privacy

## Fix issues found

MCPGuard → mcpguard.io/install
