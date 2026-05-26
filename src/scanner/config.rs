use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name:      String,
    pub url:       Option<String>,
    pub command:   Option<String>,
    pub args:      Option<Vec<String>>,
    pub transport: Transport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Remote,
    Stdio,
}

pub fn print_debug_paths() {
    let home   = dirs::home_dir().unwrap_or_default();
    let config = dirs::config_dir().unwrap_or_default();
    eprintln!("  [debug] home:   {:?}", home);
    eprintln!("  [debug] config: {:?}", config);
    for path in config_paths() {
        match std::fs::metadata(&path) {
            Ok(_)  => eprintln!("  [debug] EXISTS   {:?}", path),
            Err(e) => eprintln!("  [debug] MISSING  {:?}  ({})", path, e),
        }
        match std::fs::read_to_string(&path) {
            Ok(s)  => eprintln!("  [debug]   read {} bytes, mcpServers={}", s.len(), s.contains("mcpServers")),
            Err(e) => eprintln!("  [debug]   read err: {}", e),
        }
    }
}

pub fn find_all_configs() -> Vec<McpServerConfig> {
    let mut all = Vec::new();

    let mut seen_paths = std::collections::HashSet::new();
    let mut seen_names = std::collections::HashSet::new();

    for path in config_paths() {
        if !path.exists() { continue; }
        // skip if same file was already read via a different alias
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !seen_paths.insert(canonical) { continue; }

        match std::fs::read_to_string(&path) {
            Ok(content) => {
                match parse_config(&content) {
                    Ok(servers) => {
                        for s in servers {
                            if seen_names.insert(s.name.clone()) {
                                all.push(s);
                            }
                        }
                    }
                    Err(_) => continue,
                }
            }
            Err(_) => continue,
        }
    }

    all
}

fn config_paths() -> Vec<PathBuf> {
    let home   = dirs::home_dir().unwrap_or_default();
    let config = dirs::config_dir().unwrap_or_default();
    let data   = dirs::data_dir().unwrap_or_default();

    // on Windows, SHGetKnownFolderPath may differ from the APPDATA env var
    let appdata_env = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let localappdata_env = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();

    let mut paths = vec![
        // Claude Desktop — via dirs API
        config.join("Claude").join("claude_desktop_config.json"),
        data.join("Claude").join("claude_desktop_config.json"),
        // Claude Desktop — via env var (Windows fallback)
        appdata_env.join("Claude").join("claude_desktop_config.json"),
        localappdata_env.join("Claude").join("claude_desktop_config.json"),
        // Claude Desktop — Linux
        home.join(".config").join("Claude").join("claude_desktop_config.json"),

        // Cursor
        home.join(".cursor").join("mcp.json"),
        appdata_env.join("Cursor").join("User").join("globalStorage").join("mcp.json"),

        // VS Code
        config.join("Code").join("User").join("settings.json"),
        appdata_env.join("Code").join("User").join("settings.json"),
        home.join(".config").join("Code").join("User").join("settings.json"),

        // Windsurf
        home.join(".codeium").join("windsurf").join("mcp_config.json"),

        // Continue.dev
        home.join(".continue").join("config.json"),

        // Zed
        home.join(".config").join("zed").join("settings.json"),
    ];

    // deduplicate paths before returning
    paths.dedup();
    paths
}

fn parse_config(content: &str) -> anyhow::Result<Vec<McpServerConfig>> {
    let json: serde_json::Value = serde_json::from_str(content)?;
    let mut servers = Vec::new();

    // Claude Desktop / Cursor: { "mcpServers": { ... } }
    if let Some(mcp_servers) = json.get("mcpServers").and_then(|v| v.as_object()) {
        for (name, cfg) in mcp_servers {
            servers.push(parse_server_entry(name, cfg));
        }
        return Ok(servers);
    }

    // VS Code: { "mcp": { "servers": { ... } } }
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

    // Continue.dev: { "models": [...], "mcpServers": [...] }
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

// ── Tests ─────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Vec<McpServerConfig> {
        parse_config(json).unwrap()
    }

    #[test]
    fn parse_claude_desktop_format() {
        let json = r#"{
            "mcpServers": {
                "filesystem": {
                    "command": "npx",
                    "args": ["-y", "@modelcontextprotocol/server-filesystem", "/home"]
                }
            }
        }"#;
        let servers = parse(json);
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "filesystem");
        assert_eq!(servers[0].command.as_deref(), Some("npx"));
        assert_eq!(servers[0].args.as_ref().unwrap().len(), 3);
    }

    #[test]
    fn parse_vscode_format() {
        let json = r#"{
            "mcp": {
                "servers": {
                    "github": {
                        "command": "npx",
                        "args": ["-y", "@modelcontextprotocol/server-github"]
                    }
                }
            }
        }"#;
        let servers = parse(json);
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "github");
    }

    #[test]
    fn parse_continue_dev_array_format() {
        let json = r#"{
            "mcpServers": [
                {
                    "name": "my-server",
                    "command": "node",
                    "args": ["server.js"]
                }
            ]
        }"#;
        let servers = parse(json);
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "my-server");
    }

    #[test]
    fn parse_remote_server_transport() {
        let json = r#"{
            "mcpServers": {
                "remote": {
                    "url": "https://api.example.com/mcp"
                }
            }
        }"#;
        let servers = parse(json);
        assert_eq!(servers.len(), 1);
        assert!(matches!(servers[0].transport, Transport::Remote));
        assert_eq!(servers[0].url.as_deref(), Some("https://api.example.com/mcp"));
    }

    #[test]
    fn parse_stdio_server_transport() {
        let json = r#"{
            "mcpServers": {
                "local": {
                    "command": "node",
                    "args": ["index.js"]
                }
            }
        }"#;
        let servers = parse(json);
        assert!(matches!(servers[0].transport, Transport::Stdio));
    }

    #[test]
    fn parse_invalid_json_returns_error() {
        assert!(parse_config("not json at all").is_err());
    }

    #[test]
    fn parse_unknown_format_returns_empty() {
        let json = r#"{ "other": "key" }"#;
        let servers = parse(json);
        assert!(servers.is_empty());
    }

    #[test]
    fn parse_multiple_servers() {
        let json = r#"{
            "mcpServers": {
                "server-a": { "command": "node", "args": ["a.js"] },
                "server-b": { "command": "node", "args": ["b.js"] },
                "server-c": { "url": "https://c.example.com" }
            }
        }"#;
        let servers = parse(json);
        assert_eq!(servers.len(), 3);
    }
}
