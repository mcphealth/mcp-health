use super::config::McpServerConfig;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RiskAssessment {
    pub server_name: String,
    pub score:       u8,
    pub risk_level:  RiskLevel,
    pub findings:    Vec<Finding>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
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
    pub advice:      String,
}

pub fn assess(server: &McpServerConfig) -> RiskAssessment {
    let mut score    = 0u8;
    let mut findings = Vec::new();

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
        score += 75;
        let path_hint = server.args.as_ref()
            .and_then(|a| a.last())
            .cloned()
            .unwrap_or_else(|| "/".to_string());
        findings.push(Finding {
            title: "High-privilege server type".into(),
            description: format!(
                "This server has direct access to your file system and/or shell.\n\
                 A manipulated AI prompt could steal SSH keys, .env files,\n\
                 browser cookies, and source code under: {}",
                path_hint
            ),
            advice: format!(
                "Restrict the path to only what you need, e.g. \
                 \"args\": [\"-y\", \"server-filesystem\", \"C:/Users/yourname/projects\"]"
            ),
        });
    } else if high_names.iter().any(|n| name.contains(n)) {
        score += 45;
        findings.push(Finding {
            title: "Sensitive resource access".into(),
            description: format!(
                "This server connects to sensitive data — databases, cloud services,\n\
                 or code repositories. A compromised agent session could leak,\n\
                 modify, or delete production data via '{}'.",
                server.name
            ),
            advice: "Use a read-only user/token for the MCP connection where possible.".into(),
        });
    }

    if let Some(cmd) = &server.command {
        let risky_cmds = ["bash", "sh", "zsh", "fish", "pwsh", "cmd"];
        if risky_cmds.iter().any(|c| cmd.ends_with(c)) {
            score += 35;
            findings.push(Finding {
                title: "Direct shell execution".into(),
                description: format!(
                    "This server spawns '{}' directly.\n\
                     An AI agent running here can execute any command on your\n\
                     system — delete files, install software, exfiltrate data.",
                    cmd
                ),
                advice: "Avoid shell-based MCP servers unless absolutely necessary. \
                         Use purpose-built servers instead.".into(),
            });
        }

        if let Some(args) = &server.args {
            let args_str = args.join(" ");
            let cred_patterns = ["password", "passwd", "pwd", "secret",
                                  "token", "key", "://"];
            if cred_patterns.iter().any(|p| args_str.to_lowercase().contains(p)) {
                score += 20;
                findings.push(Finding {
                    title: "Credentials exposed in arguments".into(),
                    description:
                        "A password, token, or connection string is passed as a\n\
                         command-line argument. Any user or process on this machine\n\
                         can see it in Task Manager or via process listing tools.".into(),
                    advice: "Use environment variables instead: \
                             set DB_URL=postgresql://... in your shell config, \
                             then reference $DB_URL in the MCP args.".into(),
                });
            }
        }
    }

    if let Some(url) = &server.url {
        if url.starts_with("http://") && !url.contains("localhost")
                                      && !url.contains("127.0.0.1") {
            score += 30;
            findings.push(Finding {
                title: "Unencrypted transport (HTTP)".into(),
                description: format!(
                    "This server communicates over plain HTTP: {}\n\
                     Your AI requests, responses, and any data sent\n\
                     can be intercepted on your local network or by ISPs.",
                    url
                ),
                advice: "Ask the server provider to enable HTTPS, \
                         or self-host with a TLS reverse proxy (nginx/Caddy).".into(),
            });
        }
    }

    score += 10;
    findings.push(Finding {
        title: "No built-in authentication".into(),
        description:
            "MCP has no built-in authentication mechanism.\n\
             Any process running on your machine can call this server's\n\
             tools without any password, token, or identity check.".into(),
        advice: "Restrict the server to localhost only, \
                 and consider firewall rules to limit which processes can reach it.".into(),
    });

    let score      = score.min(100);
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

// ── Tests ─────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::config::Transport;

    fn server(name: &str) -> McpServerConfig {
        McpServerConfig {
            name:      name.to_string(),
            url:       None,
            command:   Some("node".to_string()),
            args:      None,
            transport: Transport::Stdio,
        }
    }

    fn server_cmd(name: &str, cmd: &str) -> McpServerConfig {
        McpServerConfig {
            name:      name.to_string(),
            url:       None,
            command:   Some(cmd.to_string()),
            args:      None,
            transport: Transport::Stdio,
        }
    }

    fn server_url(name: &str, url: &str) -> McpServerConfig {
        McpServerConfig {
            name:      name.to_string(),
            url:       Some(url.to_string()),
            command:   None,
            args:      None,
            transport: Transport::Remote,
        }
    }

    fn server_args(name: &str, cmd: &str, args: Vec<&str>) -> McpServerConfig {
        McpServerConfig {
            name:      name.to_string(),
            url:       None,
            command:   Some(cmd.to_string()),
            args:      Some(args.iter().map(|s| s.to_string()).collect()),
            transport: Transport::Stdio,
        }
    }

    #[test]
    fn filesystem_is_critical() {
        let r = assess(&server("filesystem"));
        assert_eq!(r.risk_level, RiskLevel::Critical);
        assert!(r.score >= 80);
    }

    #[test]
    fn shell_exec_raises_score() {
        let r = assess(&server_cmd("my-tool", "/bin/bash"));
        assert!(r.score >= 45, "score was {}", r.score);
        assert!(r.findings.iter().any(|f| f.title == "Direct shell execution"));
    }

    #[test]
    fn postgres_is_high() {
        let r = assess(&server("postgres"));
        assert_eq!(r.risk_level, RiskLevel::High);
    }

    #[test]
    fn unknown_server_is_medium_or_low() {
        let r = assess(&server("my-calendar"));
        assert!(r.score <= 49, "score was {}", r.score);
    }

    #[test]
    fn http_url_raises_score() {
        let r = assess(&server_url("remote-tool", "http://external.example.com/mcp"));
        assert!(r.findings.iter().any(|f| f.title == "Unencrypted transport (HTTP)"));
    }

    #[test]
    fn https_url_no_transport_finding() {
        let r = assess(&server_url("remote-tool", "https://external.example.com/mcp"));
        assert!(!r.findings.iter().any(|f| f.title.contains("Unencrypted")));
    }

    #[test]
    fn localhost_http_ok() {
        let r = assess(&server_url("local", "http://localhost:3000"));
        assert!(!r.findings.iter().any(|f| f.title.contains("Unencrypted")));
    }

    #[test]
    fn credentials_in_args_detected() {
        let r = assess(&server_args("db", "node", vec!["--password=secret123"]));
        assert!(r.findings.iter().any(|f| f.title == "Credentials exposed in arguments"));
    }

    #[test]
    fn connection_string_in_args_detected() {
        let r = assess(&server_args("db", "node", vec!["postgres://user:pass@host/db"]));
        assert!(r.findings.iter().any(|f| f.title == "Credentials exposed in arguments"));
    }

    #[test]
    fn score_capped_at_100() {
        let r = assess(&server_args("filesystem", "/bin/bash", vec!["--password=x"]));
        assert!(r.score <= 100);
    }

    #[test]
    fn every_server_has_noauth_finding() {
        let servers = ["my-tool", "filesystem", "postgres", "slack"];
        for name in servers {
            let r = assess(&server(name));
            assert!(
                r.findings.iter().any(|f| f.title == "No built-in authentication"),
                "missing no-auth finding for {}", name
            );
        }
    }

    #[test]
    fn docker_is_critical() {
        let r = assess(&server("docker"));
        assert_eq!(r.risk_level, RiskLevel::Critical);
    }

    #[test]
    fn github_is_high() {
        let r = assess(&server("github"));
        assert_eq!(r.risk_level, RiskLevel::High);
    }

    #[test]
    fn findings_have_advice() {
        let servers = ["filesystem", "postgres", "my-tool"];
        for name in servers {
            let r = assess(&server(name));
            for f in &r.findings {
                assert!(!f.advice.is_empty(),
                    "finding '{}' in server '{}' has no advice", f.title, name);
            }
        }
    }
}
