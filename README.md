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



Plaintext
Running mcp-health scan...

  Scanning MCP environment...

  Found 3 MCP servers
  ══════════════════════════════════════════════════

  🔴 filesystem  —  85/100  [CRITICAL]

      ├─ High-privilege server type
         This server has direct access to your file system and/or shell.
         A manipulated AI prompt could steal SSH keys, .env files,
         browser cookies, and source code under: C:/Users
         💡 Restrict the path to only what you need, e.g. "args": ["-y", "server-filesystem", "C:/Users/yourname/projects"]

      └─ No built-in authentication
         MCP has no built-in authentication mechanism.
         Any process running on your machine can call this server's
         tools without any password, token, or identity check.
         💡 Restrict the server to localhost only, and consider firewall rules to limit which processes can reach it.

  ──────────────────────────────────────────────

  🟠  github  —  55/100  [HIGH]

      ├─ Sensitive resource access
         This server connects to sensitive data — databases, cloud services,
         or code repositories. A compromised agent session could leak,
         modify, or delete production data via 'github'.
         💡 Use a read-only user/token for the MCP connection where possible.

      └─ No built-in authentication
         MCP has no built-in authentication mechanism.
         Any process running on your machine can call this server's
         tools without any password, token, or identity check.
         💡 Restrict the server to localhost only, and consider firewall rules to limit which processes can reach it.

  ──────────────────────────────────────────────

  🟠  postgres  —  75/100  [HIGH]

      ├─ Sensitive resource access
         This server connects to sensitive data — databases, cloud services,
         or code repositories. A compromised agent session could leak,
         modify, or delete production data via 'postgres'.
         💡 Use a read-only user/token for the MCP connection where possible.

      ├─ Credentials exposed in arguments
         A password, token, or connection string is passed as a
         command-line argument. Any user or process on this machine
         can see it in Task Manager or via process listing tools.
         💡 Use environment variables instead: set DB_URL=postgresql://... in your shell config, then reference $DB_URL in the MCP args.

      └─ No built-in authentication
         MCP has no built-in authentication mechanism.
         Any process running on your machine can call this server's
         tools without any password, token, or identity check.
         💡 Restrict the server to localhost only, and consider firewall rules to limit which processes can reach it.

  ──────────────────────────────────────────────

  Summary: 3 servers scanned  │  3 high/critical  │  max score 85/100
🔍 What it Checks
Shell Execution Capability: Detects whether an autonomous agent can accidentally or maliciously gain terminal/shell access to execute OS commands.

Database Credentials in Plaintext: Sniffs out exposed passwords, database strings, or authorization tokens hidden inside your standard process logs or task manager.

Unencrypted Transport: Pinpoints unencrypted network channels allowing data tampering or interception.

Overprivileged Server Types: Highlights servers mapped to broad, sensitive root paths (like C:/Users or /) instead of isolated project directories.

Missing Authentication Layer: Identifies exposed endpoints accessible to any rogue local background process without credential handshakes.

🚀 Moving to Production? Meet MCPGuard Enterprise
While this free scanner helps you secure your local development sandbox, production AI agents interacting with real customer data require runtime behavioral protection.

Opal or Venice grant the identity access. MCPGuard governs what is done with it.

MCPGuard 2.0 acts as a lightweight, high-performance runtime proxy (WAF) for AI agents:

Protocol-Level Enforcement (200ms Latency): Deep parsing of SQL strings, argument limits, and API payloads before execution.

Dynamic Mitigation (Step-Up): Instead of binary block/allow rules, triggers context-aware human-in-the-loop (2FA) requests for anomalous actions.

Budget Tracking: Prevents DoS and resource draining on critical tools.

👉 Secure your production agents with MCPGuard Enterprise (Insert your landing page link here)

🛡️ License & Contributing
Contributions are welcome! This tool is open-source under the MIT License. Feel free to open an issue or submit a PR to add new security rules.
