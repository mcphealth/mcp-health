# MCP Vulnerability & Health Scanner

Free vulnerability scanner for your MCP environment.
Finds security risks in your AI agent setup in under 60 seconds.

## Install

```bash
npx mcp-vulnerability-scanner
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
