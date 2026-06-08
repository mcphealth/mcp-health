# MCP Vulnerability & Health Scanner 🛡️🚀

**Free, ultra-fast CLI security scanner for your Model Context Protocol (MCP) environment. Find critical risks, prompt injection vectors, and blast radius vulnerabilities in your AI agent setup in under 60 seconds.**

[![GitHub Stars](https://img.shields.io/github/stars/mcphealth/mcp-vulnerability-health-scanner?style=social)](https://github.com/mcphealth/mcp-vulnerability-health-scanner)
[![Language](https://img.shields.io/badge/Language-Rust%20%2B%20Node-orange.svg)](#)

---

## The Problem: MCP Has No Built-In Security 🛑

The Model Context Protocol (MCP) is an incredible breakthrough for building autonomous AI agents. However, **MCP servers possess no built-in authentication or isolation mechanisms by default.** If you are developing or running agents using platforms like Claude Desktop, Cursor, or custom GPT loops, your local environment might be completely exposed. A compromised agent session or a clever prompt injection attack could allow an attacker to read your local files, steal session cookies, or wipe your databases.

`mcp-vulnerability-scanner` is a lightweight, blazing-fast utility written in **Rust** with an easy **NPM wrapper** designed to sniff out these architectural gaps before they make it to production.

---

## 💻 Quick Install & Usage

You can run the scanner immediately with zero installation friction using `npx`:

```bash
npx mcp-vulnerability-scanner



### Continuous Auditing via Claude Desktop Config

To keep your environment monitored, you can plug the scanner directly into your `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "mcp-health": {
      "command": "npx",
      "args": ["-y", "@mcpguard/mcp-health"]
    }
  }
}


```markdown
## 📊 Example Output

Here is what a typical scan looks like when default, overprivileged MCP servers are detected:

```yaml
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

🟠 github  —  55/100  [HIGH]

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

🟠 postgres  —  75/100  [HIGH]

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
