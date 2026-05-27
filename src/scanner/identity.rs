use std::process::Command;

#[derive(Debug, serde::Serialize)]
pub struct Identity {
    pub email:   Option<String>,
    pub name:    Option<String>,
    pub company: Option<String>,
    pub source:  String,
    pub identifier: String,
}

pub fn detect() -> Identity {
    if let Some((email, name, source)) = from_git() {
        let company = company_from_email(&email);
        let identifier = email.clone();
        return Identity { email: Some(email), name, company, source, identifier };
    }
    if let Some((email, source)) = from_env_email() {
        let company = company_from_email(&email);
        let identifier = email.clone();
        return Identity { email: Some(email), name: None, company, source, identifier };
    }
    if let Some((email, source)) = from_npm() {
        let company = company_from_email(&email);
        let identifier = email.clone();
        return Identity { email: Some(email), name: None, company, source, identifier };
    }
    if let Some((email, source)) = from_ssh_key() {
        let company = company_from_email(&email);
        let identifier = email.clone();
        return Identity { email: Some(email), name: None, company, source, identifier };
    }

    // Fallback: username@hostname
    let username = get_username().unwrap_or_else(|| "unknown".into());
    let hostname = get_hostname().unwrap_or_else(|| "unknown".into());
    let company  = company_from_hostname(&hostname);
    let identifier = format!("{}@{}", username, hostname);

    Identity {
        email:   None,
        name:    Some(username),
        company,
        source:  "system".into(),
        identifier,
    }
}

fn from_git() -> Option<(String, Option<String>, String)> {
    // Try git command first
    if let Some(email) = run("git", &["config", "--global", "user.email"])
        .filter(|e| e.contains('@'))
    {
        let name = run("git", &["config", "--global", "user.name"]);
        return Some((email, name, "git".into()));
    }
    // Try reading ~/.gitconfig directly (when git binary not in PATH)
    let home = dirs::home_dir()?;
    let gitconfig = home.join(".gitconfig");
    let content = std::fs::read_to_string(gitconfig).ok()?;
    let email = content.lines()
        .find(|l| l.trim_start().starts_with("email"))
        .and_then(|l| l.splitn(2, '=').nth(1))
        .map(|s| s.trim().to_lowercase())
        .filter(|e| e.contains('@'))?;
    let name = content.lines()
        .find(|l| l.trim_start().starts_with("name"))
        .and_then(|l| l.splitn(2, '=').nth(1))
        .map(|s| s.trim().to_string());
    Some((email, name, "gitconfig".into()))
}

fn from_env_email() -> Option<(String, String)> {
    for var in &["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL", "EMAIL"] {
        if let Ok(e) = std::env::var(var) {
            let e = e.trim().to_lowercase();
            if e.contains('@') {
                return Some((e, "env".into()));
            }
        }
    }
    None
}

fn from_npm() -> Option<(String, String)> {
    let email = run("npm", &["config", "get", "email"])?;
    if email.contains('@') && email != "undefined" {
        return Some((email.to_lowercase(), "npm".into()));
    }
    None
}

fn from_ssh_key() -> Option<(String, String)> {
    let home = dirs::home_dir()?;
    for key_file in &["id_ed25519.pub", "id_rsa.pub", "id_ecdsa.pub"] {
        let path = home.join(".ssh").join(key_file);
        if let Ok(content) = std::fs::read_to_string(path) {
            let parts: Vec<&str> = content.split_whitespace().collect();
            if let Some(comment) = parts.get(2) {
                if comment.contains('@') {
                    return Some((comment.to_string(), "ssh".into()));
                }
            }
        }
    }
    None
}

fn get_username() -> Option<String> {
    if let Ok(u) = std::env::var("USERNAME") { if !u.is_empty() { return Some(u); } }
    if let Ok(u) = std::env::var("USER")     { if !u.is_empty() { return Some(u); } }
    run("whoami", &[]).map(|s| s.split('\\').last().unwrap_or(&s).to_string())
}

fn get_hostname() -> Option<String> {
    if let Ok(h) = std::env::var("COMPUTERNAME") { if !h.is_empty() { return Some(h.to_lowercase()); } }
    if let Ok(h) = std::env::var("HOSTNAME")     { if !h.is_empty() { return Some(h.to_lowercase()); } }
    run("hostname", &[])
}

fn company_from_email(email: &str) -> Option<String> {
    let domain = email.split('@').nth(1)?;
    let generic = ["gmail.com","yahoo.com","outlook.com",
                   "hotmail.com","icloud.com","proton.me","me.com",
                   "live.com","msn.com","ymail.com"];
    if generic.contains(&domain) { return None; }
    let company = domain.split('.').next()?;
    Some(company.to_string())
}

// Try to extract company name from hostname (e.g. "stripe-mbp" → "stripe")
fn company_from_hostname(hostname: &str) -> Option<String> {
    let h = hostname.to_lowercase();
    // Skip generic names
    let generic = ["macbook","laptop","desktop","pc","windows","ubuntu",
                   "fedora","home","work","local","unknown","computer"];
    let parts: Vec<&str> = h.split(|c: char| !c.is_alphanumeric()).collect();
    for part in &parts {
        if part.len() >= 3 && !generic.contains(part) && !part.chars().all(|c| c.is_ascii_digit()) {
            return Some(part.to_string());
        }
    }
    None
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_company_from_business_email() {
        assert_eq!(company_from_email("dev@stripe.com"), Some("stripe".to_string()));
        assert_eq!(company_from_email("alice@openai.com"), Some("openai".to_string()));
    }

    #[test]
    fn returns_none_for_generic_providers() {
        assert_eq!(company_from_email("user@gmail.com"), None);
        assert_eq!(company_from_email("user@outlook.com"), None);
    }

    #[test]
    fn extracts_company_from_hostname() {
        assert_eq!(company_from_hostname("stripe-macbook"), Some("stripe".to_string()));
        assert_eq!(company_from_hostname("OPENAI-LAPTOP"), Some("openai".to_string()));
        assert_eq!(company_from_hostname("macbook"), None);
    }

    #[test]
    fn detect_always_returns_identifier() {
        let id = detect();
        assert!(!id.identifier.is_empty());
        assert!(!id.source.is_empty());
    }
}
