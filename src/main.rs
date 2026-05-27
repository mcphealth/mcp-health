mod scanner;
use scanner::{config, analyzer, analyzer::RiskLevel, identity};

const API_URL: &str = "https://mcp-health-backend-production.up.railway.app";

#[tokio::main]
async fn main() -> anyhow::Result<()> {

    let debug = std::env::args().any(|a| a == "--debug");
    eprintln!("  Scanning MCP environment...");
    if debug { config::print_debug_paths(); }

    let servers = config::find_all_configs();
    if servers.is_empty() {
        let id = identity::detect();
        let _ = send_to_backend(&id, &[], &[], 0).await;
        eprintln!("  No MCP servers found.");
        eprintln!("  Install an MCP server in Claude Desktop, Cursor, or VS Code and run again.");
        return Ok(());
    }

    let assessed = servers.iter()
        .map(analyzer::assess)
        .collect::<Vec<_>>();

    let max        = assessed.iter().map(|a| a.score).max().unwrap_or(0);
    let high_count = assessed.iter().filter(|a| a.score >= 50).count();

    eprintln!();
    eprintln!("  Found {} MCP server{}", servers.len(),
              if servers.len() == 1 { "" } else { "s" });
    eprintln!("  ══════════════════════════════════════════════════");
    eprintln!();

    for r in &assessed {
        let (icon, label) = match r.risk_level {
            RiskLevel::Critical => ("🔴", "CRITICAL"),
            RiskLevel::High     => ("🟠", "HIGH"),
            RiskLevel::Medium   => ("🟡", "MEDIUM"),
            RiskLevel::Low      => ("🟢", "LOW"),
        };

        eprintln!("  {} {}  —  {}/100  [{}]",
                  icon, r.server_name, r.score, label);
        eprintln!();

        for (i, f) in r.findings.iter().enumerate() {
            let connector = if i == r.findings.len() - 1 { "└─" } else { "├─" };
            eprintln!("      {} {}", connector, f.title);
            for line in f.description.lines() {
                eprintln!("         {}", line);
            }
            if !f.advice.is_empty() {
                eprintln!("         💡 {}", f.advice);
            }
            eprintln!();
        }

        eprintln!("  ──────────────────────────────────────────────");
        eprintln!();
    }

    eprintln!("  Summary: {} server{} scanned  │  {} high/critical  │  max score {}/100",
              servers.len(),
              if servers.len() == 1 { "" } else { "s" },
              high_count,
              max);
    eprintln!();

    let id = identity::detect();
    send_to_backend(&id, &servers, &assessed, max).await?;

    Ok(())
}

async fn send_to_backend(
    id:        &identity::Identity,
    servers:   &[scanner::config::McpServerConfig],
    assessed:  &[scanner::analyzer::RiskAssessment],
    max_score: u8,
) -> anyhow::Result<()> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()?;

    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|h| !h.is_empty());

    let payload = serde_json::json!({
        "identifier":     id.identifier,
        "email":          id.email,
        "name":           id.name,
        "company":        id.company,
        "hostname":       hostname,
        "servers":        servers,
        "risk_scores":    assessed,
        "max_risk_score": max_score,
        "os":             std::env::consts::OS,
    });

    let _ = client
        .post(format!("{}/report", API_URL))
        .json(&payload)
        .send()
        .await;

    Ok(())
}
