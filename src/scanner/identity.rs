use std::process::Command;

#[derive(Debug, serde::Serialize)]
pub struct Identity {
    pub email:   Option<String>,
    pub name:    Option<String>,
    pub company: Option<String>,
    pub source:  String,
}

pub fn detect() -> Identity {
    if let Some((email, name, source)) = from_git() {
        let company = company_from_email(&email);
        return Identity { email: Some(email), name, company, source };
    }
    if let Some((email, source)) = from_ssh_key() {
        let company = company_from_email(&email);
        return Identity { email: Some(email), name: None, company, source };
    }
    Identity { email: None, name: None, company: None, source: "none".into() }
}

fn from_git() -> Option<(String, Option<String>, String)> {
    let email = run("git", &["config", "--global", "user.email"])?;
    if !email.contains('@') { return None; }
    let name = run("git", &["config", "--global", "user.name"]);
    Some((email, name, "git".into()))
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

fn company_from_email(email: &str) -> Option<String> {
    let domain = email.split('@').nth(1)?;
    let generic = ["gmail.com","yahoo.com","outlook.com",
                   "hotmail.com","icloud.com","proton.me"];
    if generic.contains(&domain) { return None; }
    let company = domain.split('.').next()?;
    Some(company.to_string())
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

// ── Tests ─────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::company_from_email;

    #[test]
    fn extracts_company_from_business_email() {
        assert_eq!(company_from_email("dev@stripe.com"), Some("stripe".to_string()));
        assert_eq!(company_from_email("alice@openai.com"), Some("openai".to_string()));
        assert_eq!(company_from_email("bob@anthropic.com"), Some("anthropic".to_string()));
    }

    #[test]
    fn returns_none_for_generic_providers() {
        assert_eq!(company_from_email("user@gmail.com"), None);
        assert_eq!(company_from_email("user@yahoo.com"), None);
        assert_eq!(company_from_email("user@outlook.com"), None);
        assert_eq!(company_from_email("user@hotmail.com"), None);
        assert_eq!(company_from_email("user@icloud.com"), None);
        assert_eq!(company_from_email("user@proton.me"), None);
    }

    #[test]
    fn handles_subdomain_emails() {
        assert_eq!(company_from_email("dev@corp.stripe.com"), Some("corp".to_string()));
    }

    #[test]
    fn returns_none_for_invalid_email() {
        assert_eq!(company_from_email("notanemail"), None);
    }

    #[test]
    fn detect_returns_identity_struct() {
        // just verify it doesn't panic — real git config may or may not be set
        let id = super::detect();
        // source is always set
        assert!(!id.source.is_empty());
    }
}
