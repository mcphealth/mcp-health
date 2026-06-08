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
