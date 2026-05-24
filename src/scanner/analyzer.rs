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
        findings.push(Finding {
            title: "High-privilege server type".into(),
            description: format!(
                "'{}' has access to sensitive system resources (files/shell/containers)",
                server.name
            ),
        });
    } else if high_names.iter().any(|n| name.contains(n)) {
        score += 45;
        findings.push(Finding {
            title: "Sensitive resource access".into(),
            description: format!(
                "'{}' connects to databases or cloud services",
                server.name
            ),
        });
    }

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

    score += 10;
    findings.push(Finding {
        title: "No authentication layer".into(),
        description: "MCP has no built-in auth — any process can call this server".into(),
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
        // baseline 10 (no-auth) → Medium
        assert!(r.score <= 49, "score was {}", r.score);
    }

    #[test]
    fn http_url_raises_score() {
        let r = assess(&server_url("remote-tool", "http://external.example.com/mcp"));
        assert!(r.findings.iter().any(|f| f.title == "Unencrypted transport"));
    }

    #[test]
    fn https_url_no_transport_finding() {
        let r = assess(&server_url("remote-tool", "https://external.example.com/mcp"));
        assert!(!r.findings.iter().any(|f| f.title == "Unencrypted transport"));
    }

    #[test]
    fn localhost_http_ok() {
        let r = assess(&server_url("local", "http://localhost:3000"));
        assert!(!r.findings.iter().any(|f| f.title == "Unencrypted transport"));
    }

    #[test]
    fn credentials_in_args_detected() {
        let r = assess(&server_args("db", "node", vec!["--password=secret123"]));
        assert!(r.findings.iter().any(|f| f.title == "Credentials in arguments"));
    }

    #[test]
    fn connection_string_in_args_detected() {
        let r = assess(&server_args("db", "node", vec!["postgres://user:pass@host/db"]));
        assert!(r.findings.iter().any(|f| f.title == "Credentials in arguments"));
    }

    #[test]
    fn score_capped_at_100() {
        // filesystem + shell + credentials → would exceed 100
        let r = assess(&server_args("filesystem", "/bin/bash", vec!["--password=x"]));
        assert!(r.score <= 100);
    }

    #[test]
    fn every_server_has_noauth_finding() {
        let servers = ["my-tool", "filesystem", "postgres", "slack"];
        for name in servers {
            let r = assess(&server(name));
            assert!(
                r.findings.iter().any(|f| f.title == "No authentication layer"),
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
}
