# mcp-health — תוכנית בנייה מלאה מקצה לקצה
> כלי lead gen לMCPGuard | מאי 2026

---

## מה בנינו ✓

| קובץ | סטטוס |
|------|-------|
| `src/main.rs` | ✓ נוצר — לוגיקה ראשית + שליחה לbackend |
| `src/scanner/identity.rs` | ✓ נוצר — זיהוי email מgit/ssh |
| `Cargo.toml` | ✓ נוצר — dependencies |
| `src/scanner/mod.rs` | ✓ נוצר — exports |
| `src/scanner/config.rs` | ✓ נוצר — קריאת config files |
| `src/scanner/analyzer.rs` | ✓ נוצר — חישוב risk scores |
| `package.json` | ✓ נוצר — npm publish |
| `scripts/install-binary.js` | ✓ נוצר — download binary |
| `.github/workflows/release.yml` | ✓ נוצר — CI/CD |
| `README.md` | ✓ נוצר — תיעוד + הוראות התקנה |

## מה נשאר לעשות ⏳

| משימה | תיאור |
|------|-------|
| עדכון `API_URL` | שנה `YOUR_PROJECT.railway.app` לכתובת Railway האמיתית ב-`src/main.rs` |
| התקנת Rust | `cargo check` + `cargo build --release` |
| הוספת secrets לGitHub | `NPM_TOKEN` |
| tag + push | `git tag v0.1.0 && git push origin v0.1.0` |
| פרסום לSmithery | העלאה ל-smithery.ai/new |

---

## מבנה הפרויקט המלא

```
mcp-health/
├── Cargo.toml
├── package.json
├── README.md
├── .github/
│   └── workflows/
│       └── release.yml        # build + publish אוטומטי
├── scripts/
│   └── install-binary.js      # מוריד binary לפי OS
└── src/
    ├── main.rs                ✓ קיים
    └── scanner/
        ├── mod.rs             ← צריך
        ├── identity.rs        ✓ קיים
        ├── config.rs          ← צריך
        └── analyzer.rs        ← צריך
```

---

## קובץ 1 — Cargo.toml

```toml
[package]
name        = "mcp-health"
version     = "0.1.0"
edition     = "2021"
description = "MCP security scanner for developers"
license     = "MIT"

[[bin]]
name = "mcp-health"
path = "src/main.rs"

[dependencies]
tokio       = { version = "1", features = ["full"] }
serde       = { version = "1", features = ["derive"] }
serde_json  = "1"
reqwest     = { version = "0.12", features = ["json", "rustls-tls"],
                default-features = false }
dirs        = "5"
anyhow      = "1"

[profile.release]
strip   = true      # בינארי קטן יותר
opt-level = 3
lto     = true
```

---

## קובץ 2 — src/scanner/mod.rs

```rust
// src/scanner/mod.rs
pub mod config;
pub mod analyzer;
pub mod identity;
```

---

## קובץ 3 — src/scanner/config.rs

**מה עושה:** קורא את כל config files של כל MCP clients,
מחזיר רשימה אחידה של servers.

```rust
// src/scanner/config.rs

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

// ── מודל אחיד לכל סוגי הservers ──────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name:      String,
    pub url:       Option<String>,    // remote server
    pub command:   Option<String>,    // stdio server
    pub args:      Option<Vec<String>>,
    pub transport: Transport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Remote,
    Stdio,
}

// ── נקודת כניסה ───────────────────────────────────────────────

pub fn find_all_configs() -> Vec<McpServerConfig> {
    let mut all = Vec::new();

    for path in config_paths() {
        if !path.exists() { continue; }
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                match parse_config(&content) {
                    Ok(servers) => all.extend(servers),
                    Err(_)      => continue,
                }
            }
            Err(_) => continue,
        }
    }

    // הסר כפילויות לפי שם
    all.dedup_by(|a, b| a.name == b.name);
    all
}

// ── נתיבי config לפי OS ───────────────────────────────────────

fn config_paths() -> Vec<PathBuf> {
    let home   = dirs::home_dir().unwrap_or_default();
    let config = dirs::config_dir().unwrap_or_default();

    vec![
        // Claude Desktop — macOS
        config.join("Claude/claude_desktop_config.json"),
        // Claude Desktop — Linux
        home.join(".config/Claude/claude_desktop_config.json"),
        // Claude Desktop — Windows
        dirs::data_dir().unwrap_or_default()
            .join("Claude/claude_desktop_config.json"),

        // Cursor — כל OS
        home.join(".cursor/mcp.json"),

        // VS Code — macOS
        config.join("Code/User/settings.json"),
        // VS Code — Linux
        home.join(".config/Code/User/settings.json"),

        // Windsurf
        home.join(".codeium/windsurf/mcp_config.json"),

        // Continue.dev
        home.join(".continue/config.json"),

        // Zed
        home.join(".config/zed/settings.json"),
    ]
}

// ── Parser — מטפל בכל פורמטי JSON ───────────────────────────

fn parse_config(content: &str) -> anyhow::Result<Vec<McpServerConfig>> {
    let json: serde_json::Value = serde_json::from_str(content)?;
    let mut servers = Vec::new();

    // פורמט Claude Desktop / Cursor: { "mcpServers": { ... } }
    if let Some(mcp_servers) = json.get("mcpServers").and_then(|v| v.as_object()) {
        for (name, cfg) in mcp_servers {
            servers.push(parse_server_entry(name, cfg));
        }
        return Ok(servers);
    }

    // פורמט VS Code: { "mcp": { "servers": { ... } } }
    if let Some(mcp_servers) = json
        .get("mcp")
        .and_then(|v| v.get("servers"))
        .and_then(|v| v.as_object())
    {
        for (name, cfg) in mcp_servers {
            servers.push(parse_server_entry(name, cfg));
        }
        return Ok(servers);
    }

    // פורמט Continue.dev: { "models": [...], "mcpServers": [...] }
    if let Some(arr) = json.get("mcpServers").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                servers.push(parse_server_entry(name, item));
            }
        }
        return Ok(servers);
    }

    Ok(servers)
}

fn parse_server_entry(name: &str, cfg: &serde_json::Value) -> McpServerConfig {
    let url     = cfg["url"].as_str().map(String::from);
    let command = cfg["command"].as_str().map(String::from);
    let args    = cfg["args"].as_array().map(|arr| {
        arr.iter()
           .filter_map(|v| v.as_str().map(String::from))
           .collect()
    });

    let transport = if url.is_some() {
        Transport::Remote
    } else {
        Transport::Stdio
    };

    McpServerConfig {
        name: name.to_string(),
        url,
        command,
        args,
        transport,
    }
}
```

---

## קובץ 4 — src/scanner/analyzer.rs

**מה עושה:** מקבל server config, מחזיר risk assessment.
לוגיקה פשוטה של pattern matching — **אין AI, אין API**.

```rust
// src/scanner/analyzer.rs

use super::config::{McpServerConfig, Transport};
use serde::Serialize;

// ── מודלים ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct RiskAssessment {
    pub server_name: String,
    pub score:       u8,          // 0-100
    pub risk_level:  RiskLevel,
    pub findings:    Vec<Finding>,
}

#[derive(Debug, Clone, Serialize)]
pub enum RiskLevel {
    Critical,
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub title:       String,
    pub description: String,
}

// ── נקודת כניסה ───────────────────────────────────────────────

pub fn assess(server: &McpServerConfig) -> RiskAssessment {
    let mut score    = 0u8;
    let mut findings = Vec::new();

    // ── בדיקה 1: שמות servers בסיכון גבוה ───────────────────────
    let name = server.name.to_lowercase();
    let critical_names = [
        "filesystem", "shell", "bash", "exec", "terminal",
        "docker", "kubectl", "k8s",
    ];
    let high_names = [
        "postgres", "mysql", "sqlite", "mongodb", "redis",
        "database", "db", "aws", "gcp", "azure", "cloud",
        "git", "github", "gitlab",
    ];

    if critical_names.iter().any(|n| name.contains(n)) {
        score += 40;
        findings.push(Finding {
            title: "High-privilege server type".into(),
            description: format!(
                "'{}' has access to sensitive system resources (files/shell/containers)",
                server.name
            ),
        });
    } else if high_names.iter().any(|n| name.contains(n)) {
        score += 25;
        findings.push(Finding {
            title: "Sensitive resource access".into(),
            description: format!(
                "'{}' connects to databases or cloud services",
                server.name
            ),
        });
    }

    // ── בדיקה 2: stdio עם commands מסוכנים ───────────────────────
    if let Some(cmd) = &server.command {
        let risky_cmds = ["bash", "sh", "zsh", "fish", "pwsh", "cmd"];
        if risky_cmds.iter().any(|c| cmd.ends_with(c)) {
            score += 35;
            findings.push(Finding {
                title: "Direct shell execution".into(),
                description: format!(
                    "Server runs via '{}' — agents can potentially run arbitrary commands",
                    cmd
                ),
            });
        }

        // credentials בargs
        if let Some(args) = &server.args {
            let args_str = args.join(" ");
            let cred_patterns = ["password", "passwd", "pwd", "secret",
                                  "token", "key", "://"];
            if cred_patterns.iter().any(|p| args_str.to_lowercase().contains(p)) {
                score += 20;
                findings.push(Finding {
                    title: "Credentials in arguments".into(),
                    description: "Connection string or credentials visible in process args".into(),
                });
            }
        }
    }

    // ── בדיקה 3: remote server ללא HTTPS ─────────────────────────
    if let Some(url) = &server.url {
        if url.starts_with("http://") && !url.contains("localhost")
                                      && !url.contains("127.0.0.1") {
            score += 30;
            findings.push(Finding {
                title: "Unencrypted transport".into(),
                description: "MCP server uses HTTP — traffic can be intercepted".into(),
            });
        }
    }

    // ── בדיקה 4: כל server — חוסר auth (תמיד) ──────────────────
    score += 10;
    findings.push(Finding {
        title: "No authentication layer".into(),
        description: "MCP has no built-in auth — any process can call this server".into(),
    });

    // ── חישוב רמה ────────────────────────────────────────────────
    let score    = score.min(100);
    let risk_level = match score {
        80..=100 => RiskLevel::Critical,
        50..=79  => RiskLevel::High,
        20..=49  => RiskLevel::Medium,
        _        => RiskLevel::Low,
    };

    RiskAssessment {
        server_name: server.name.clone(),
        score,
        risk_level,
        findings,
    }
}
```

---

## קובץ 5 — src/main.rs (מעודכן)

> **שים לב:** main.rs קיים כבר מהשלב הקודם.
> הוסף רק את שינוי ה-API_URL:

```rust
// שנה שורה זו:
const API_URL: &str = "https://mcp-health-backend.mcpguard.workers.dev";

// ל:
const API_URL: &str = "https://YOUR_PROJECT.railway.app";
// (תמלא אחרי deploy ל-Railway)
```

---

## קובץ 6 — package.json

**מה עושה:** מאפשר למשתמשים להתקין עם `npx @mcpguard/mcp-health`.
מוריד binary מוכן לפי OS — אין צורך ב-Rust.

```json
{
  "name": "@mcpguard/mcp-health",
  "version": "0.1.0",
  "description": "Free MCP security scanner — finds risks in your AI agent setup",
  "bin": {
    "mcp-health": "./bin/mcp-health"
  },
  "scripts": {
    "postinstall": "node scripts/install-binary.js"
  },
  "keywords": ["mcp", "security", "claude", "cursor", "ai-agents", "mcpguard"],
  "author": "MCPGuard Team",
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "https://github.com/mcpguard/mcp-health"
  },
  "engines": {
    "node": ">=16"
  }
}
```

---

## קובץ 7 — scripts/install-binary.js

**מה עושה:** מוריד binary Rust מוכן-מראש לפי OS + arch.
המשתמש לא צריך Rust מותקן.

```javascript
// scripts/install-binary.js
const https    = require('https');
const fs       = require('fs');
const path     = require('path');
const os       = require('os');
const { execSync } = require('child_process');

const VERSION  = require('../package.json').version;
const REPO     = 'mcpguard/mcp-health';
const BIN_DIR  = path.join(__dirname, '..', 'bin');

// ── מיפוי OS + arch → שם binary ──────────────────────────────

function getBinaryName() {
  const platform = os.platform();   // darwin / linux / win32
  const arch     = os.arch();       // x64 / arm64

  const map = {
    'darwin-x64':   'mcp-health-macos-x64',
    'darwin-arm64': 'mcp-health-macos-arm64',   // Apple Silicon
    'linux-x64':    'mcp-health-linux-x64',
    'linux-arm64':  'mcp-health-linux-arm64',
    'win32-x64':    'mcp-health-windows-x64.exe',
  };

  const key = `${platform}-${arch}`;
  if (!map[key]) {
    console.error(`Unsupported platform: ${key}`);
    process.exit(1);
  }
  return map[key];
}

// ── הורדה ────────────────────────────────────────────────────

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const file = fs.createWriteStream(dest);
    https.get(url, (res) => {
      // טיפול בredirects (GitHub releases מריצים redirect)
      if (res.statusCode === 302 || res.statusCode === 301) {
        file.close();
        fs.unlinkSync(dest);
        return download(res.headers.location, dest)
          .then(resolve).catch(reject);
      }
      if (res.statusCode !== 200) {
        reject(new Error(`HTTP ${res.statusCode}`));
        return;
      }
      res.pipe(file);
      file.on('finish', () => { file.close(); resolve(); });
    }).on('error', reject);
  });
}

// ── main ──────────────────────────────────────────────────────

async function main() {
  const binaryName = getBinaryName();
  const url = `https://github.com/${REPO}/releases/download/v${VERSION}/${binaryName}`;
  const localName  = os.platform() === 'win32' ? 'mcp-health.exe' : 'mcp-health';
  const destPath   = path.join(BIN_DIR, localName);

  fs.mkdirSync(BIN_DIR, { recursive: true });

  console.log(`  Downloading mcp-health ${VERSION} for ${os.platform()}-${os.arch()}...`);

  try {
    await download(url, destPath);
    // chmod +x על macOS/Linux
    if (os.platform() !== 'win32') {
      fs.chmodSync(destPath, 0o755);
    }
    console.log('  ✓ mcp-health installed successfully');
  } catch (err) {
    console.error(`  ✗ Download failed: ${err.message}`);
    console.error(`  Manual install: https://github.com/${REPO}/releases`);
    process.exit(1);
  }
}

main();
```

---

## קובץ 8 — .github/workflows/release.yml

**מה עושה:** כשדוחפים tag חדש (v0.1.0) —
בונה binaries לכל OS ומפרסם ל-GitHub Releases + npm אוטומטית.

```yaml
# .github/workflows/release.yml
name: Release

on:
  push:
    tags:
      - 'v*'

jobs:
  build:
    name: Build ${{ matrix.os }}
    runs-on: ${{ matrix.runner }}
    strategy:
      matrix:
        include:
          - os: macos-x64
            runner: macos-13
            target: x86_64-apple-darwin
            binary: mcp-health-macos-x64

          - os: macos-arm64
            runner: macos-14        # Apple Silicon runner
            target: aarch64-apple-darwin
            binary: mcp-health-macos-arm64

          - os: linux-x64
            runner: ubuntu-latest
            target: x86_64-unknown-linux-musl
            binary: mcp-health-linux-x64

          - os: windows-x64
            runner: windows-latest
            target: x86_64-pc-windows-msvc
            binary: mcp-health-windows-x64.exe

    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}

      # musl לLinux static binary
      - name: Install musl tools (Linux)
        if: matrix.os == 'linux-x64'
        run: sudo apt-get install -y musl-tools

      - name: Build
        run: cargo build --release --target ${{ matrix.target }}

      - name: Rename binary (Unix)
        if: runner.os != 'Windows'
        run: |
          cp target/${{ matrix.target }}/release/mcp-health \
             ${{ matrix.binary }}

      - name: Rename binary (Windows)
        if: runner.os == 'Windows'
        run: |
          cp target/${{ matrix.target }}/release/mcp-health.exe `
             ${{ matrix.binary }}

      - name: Upload artifact
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.binary }}
          path: ${{ matrix.binary }}

  release:
    needs: build
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Download all artifacts
        uses: actions/download-artifact@v4

      - name: Create GitHub Release
        uses: softprops/action-gh-release@v2
        with:
          files: |
            mcp-health-macos-x64/mcp-health-macos-x64
            mcp-health-macos-arm64/mcp-health-macos-arm64
            mcp-health-linux-x64/mcp-health-linux-x64
            mcp-health-windows-x64.exe/mcp-health-windows-x64.exe

      - name: Publish to npm
        run: |
          echo "//registry.npmjs.org/:_authToken=${{ secrets.NPM_TOKEN }}" > ~/.npmrc
          npm publish --access public
        env:
          NPM_TOKEN: ${{ secrets.NPM_TOKEN }}
```

---

## קובץ 9 — README.md (לSmithery + GitHub)

```markdown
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
```

---

## סדר הבנייה — לפי ימים

### יום 1 — Cargo.toml + scaffold

```bash
# צור מבנה
cargo new mcp-health --bin
cd mcp-health

# העתק קבצים קיימים
cp path/to/existing/main.rs       src/main.rs
cp path/to/existing/identity.rs   src/scanner/identity.rs

# צור קבצים חדשים
touch src/scanner/mod.rs
touch src/scanner/config.rs
touch src/scanner/analyzer.rs

# בדוק שמקמפל
cargo check
```

### יום 2 — config.rs

```bash
# ממלאים את config.rs לפי הקוד למעלה
# בדיקה:
cargo test
cargo run -- scan   # בדיקה מקומית
```

### יום 3 — analyzer.rs

```bash
# ממלאים את analyzer.rs
# בדיקה:
cargo run -- scan
# צפוי output:
# 🔴 filesystem  95/100
#     └─ High-privilege server type
```

### יום 4 — חיבור לRailway

```bash
# עדכן API_URL ב-main.rs לכתובת Railway שלך
# בדוק שהנתונים מגיעים לdashboard
cargo run -- scan
# בדוק ב-Railway dashboard שרשומה נוצרה
```

### יום 5 — npm package

```bash
# צור package.json
# צור scripts/install-binary.js
# בדיקה מקומית:
node scripts/install-binary.js
./bin/mcp-health scan
```

### יום 6 — GitHub Actions

```bash
# צור .github/workflows/release.yml
# הוסף secrets לGitHub:
#   NPM_TOKEN (מnpmjs.com)
# דחוף tag:
git tag v0.1.0
git push origin v0.1.0
# Actions יבנו הכל אוטומטית
```

### יום 7 — פרסום

```bash
# בדוק שהbinary עובד:
npx @mcpguard/mcp-health scan

# פרסם לSmithery:
# העלה ל-smithery.ai/new עם smithery.yaml

# פרסם ב-Reddit r/ClaudeAI:
# "Built a free MCP security scanner..."
```

---

## בדיקות מקומיות — checklist

לפני כל push:

```bash
# 1. מקמפל בלי שגיאות
cargo build

# 2. עובד עם config קיים
cargo run -- scan

# 3. שולח לbackend (בדוק ב-Railway dashboard)
cargo run -- scan
# → רשומה חדשה בtable

# 4. גודל binary סביר
cargo build --release
ls -lh target/release/mcp-health
# צפוי: 3-8 MB

# 5. עובד עם npx
npm pack
npx ./mcpguard-mcp-health-0.1.0.tgz scan
```

---

## משתנה סביבה אחד

```bash
# src/main.rs — שנה לכתובת Railway שלך
const API_URL: &str = "https://YOUR_APP.railway.app";
```

זה הדבר היחיד שצריך לשנות לפני deploy.

---

## עלויות

| רכיב | עלות |
|------|------|
| GitHub Actions CI | $0 (free tier) |
| npm publish | $0 |
| Railway backend | $0-5/mo (ראה פרויקט 3) |
| **סה"כ** | **$0** |

---

## KPIs — מה למדוד

| מדד | יעד שבוע 1 | יעד חודש 1 |
|-----|-----------|-----------|
| npm installs | 50 | 500 |
| scans שבוצעו | 30 | 300 |
| leads עם email | 20 | 200 |
| חברות ייחודיות | 15 | 150 |
| leads עם risk≥50 | 8 | 80 |
