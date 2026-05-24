// src/main.rs — MCPGuard Lead Backend
// Deploy to Railway — receives scan data, shows dashboard

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::env;
use tower_http::cors::{CorsLayer, Any};
use uuid::Uuid;
use chrono::{DateTime, Utc};

// ── Models ────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
struct ReportPayload {
    email:          String,
    name:           Option<String>,
    company:        Option<String>,
    os:             Option<String>,
    servers:        Option<serde_json::Value>,
    risk_scores:    Option<serde_json::Value>,
    max_risk_score: Option<i32>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct Lead {
    id:             Uuid,
    email:          String,
    name:           Option<String>,
    company:        Option<String>,
    company_domain: Option<String>,
    os:             Option<String>,
    max_risk_score: i32,
    servers_count:  i32,
    ciso_emailed:   bool,
    created_at:     DateTime<Utc>,
}

#[derive(Clone)]
struct AppState {
    db:             PgPool,
    dashboard_pass: String,
}

// ── Main ──────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    let database_url   = env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set");
    let dashboard_pass = env::var("DASHBOARD_PASS")
        .unwrap_or_else(|_| "mcpguard2026".into());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".into());

    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    // Run migrations
    sqlx::query(include_str!("../migrations/001_initial.sql"))
        .execute(&db)
        .await
        .ok(); // ignore if already exists

    let state = AppState { db, dashboard_pass };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/report",    post(post_report))
        .route("/health",    get(health))
        .route("/",          get(dashboard))
        .route("/api/leads", get(api_leads))
        .route("/api/stats", get(api_stats))
        .layer(cors)
        .with_state(state);

    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("Listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

// ── POST /report — מקבל נתונים מה-binary ────────────────────

async fn post_report(
    State(state): State<AppState>,
    Json(payload): Json<ReportPayload>,
) -> StatusCode {
    let email = payload.email.trim().to_lowercase();
    if !email.contains('@') {
        return StatusCode::BAD_REQUEST;
    }

    let domain = email.split('@').nth(1).unwrap_or("").to_string();
    let servers_count = payload.servers
        .as_ref()
        .and_then(|s| s.as_array())
        .map(|a| a.len() as i32)
        .unwrap_or(0);

    let max_score = payload.max_risk_score.unwrap_or(0);

    let servers_json = payload.servers
        .unwrap_or(serde_json::json!([]));
    let risk_json = payload.risk_scores
        .unwrap_or(serde_json::json!([]));

    // Upsert — אם כבר קיים מייל, עדכן
    let result = sqlx::query!(
        r#"
        INSERT INTO leads
            (email, name, company, company_domain, os,
             servers_json, risk_json, max_risk_score, servers_count)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        ON CONFLICT (email) DO UPDATE SET
            name           = COALESCE(EXCLUDED.name, leads.name),
            company        = COALESCE(EXCLUDED.company, leads.company),
            os             = EXCLUDED.os,
            servers_json   = EXCLUDED.servers_json,
            risk_json      = EXCLUDED.risk_json,
            max_risk_score = EXCLUDED.max_risk_score,
            servers_count  = EXCLUDED.servers_count,
            created_at     = NOW()
        "#,
        email,
        payload.name,
        payload.company,
        domain,
        payload.os,
        servers_json,
        risk_json,
        max_score,
        servers_count,
    )
    .execute(&state.db)
    .await;

    match result {
        Ok(_)  => StatusCode::OK,
        Err(e) => {
            tracing::error!("DB error: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

// ── GET /api/leads — JSON לdashboard ──────────────────────────

#[derive(Deserialize)]
struct LeadsQuery {
    pass: Option<String>,
}

async fn api_leads(
    State(state): State<AppState>,
    Query(q): Query<LeadsQuery>,
) -> Result<Json<Vec<Lead>>, StatusCode> {
    if q.pass.as_deref() != Some(&state.dashboard_pass) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let leads = sqlx::query_as!(Lead,
        r#"
        SELECT id, email, name, company, company_domain, os,
               max_risk_score, servers_count, ciso_emailed, created_at
        FROM leads
        ORDER BY max_risk_score DESC, created_at DESC
        LIMIT 500
        "#
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(leads))
}

// ── GET /api/stats ─────────────────────────────────────────────

#[derive(Serialize)]
struct Stats {
    total_leads:   i64,
    high_risk:     i64,
    companies:     i64,
    avg_score:     f64,
}

async fn api_stats(
    State(state): State<AppState>,
    Query(q): Query<LeadsQuery>,
) -> Result<Json<Stats>, StatusCode> {
    if q.pass.as_deref() != Some(&state.dashboard_pass) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let row = sqlx::query!(
        r#"
        SELECT
            COUNT(*)                                    AS total,
            COUNT(*) FILTER (WHERE max_risk_score >= 50) AS high_risk,
            COUNT(DISTINCT company_domain)              AS companies,
            COALESCE(AVG(max_risk_score), 0)            AS avg_score
        FROM leads
        "#
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(Stats {
        total_leads: row.total.unwrap_or(0),
        high_risk:   row.high_risk.unwrap_or(0),
        companies:   row.companies.unwrap_or(0),
        avg_score:   row.avg_score.unwrap_or(0.0),
    }))
}

// ── GET / — Dashboard HTML ─────────────────────────────────────

async fn dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn health() -> &'static str {
    "ok"
}

// ── Dashboard HTML (embedded) ──────────────────────────────────

const DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>MCPGuard — Lead Dashboard</title>
<script src="https://cdnjs.cloudflare.com/ajax/libs/Chart.js/4.4.1/chart.umd.min.js"></script>
<style>
  *{box-sizing:border-box;margin:0;padding:0}
  body{font-family:system-ui,-apple-system,sans-serif;background:#0f172a;color:#e2e8f0;min-height:100vh}
  .login{display:flex;align-items:center;justify-content:center;height:100vh}
  .login-box{background:#1e293b;padding:2rem;border-radius:12px;width:320px;text-align:center}
  .login-box h1{font-size:1.4rem;margin-bottom:0.5rem;color:#f8fafc}
  .login-box p{font-size:.85rem;color:#94a3b8;margin-bottom:1.5rem}
  input{width:100%;padding:.75rem 1rem;background:#0f172a;border:1px solid #334155;
        border-radius:8px;color:#f8fafc;font-size:.9rem;margin-bottom:1rem;outline:none}
  input:focus{border-color:#3b82f6}
  button{width:100%;padding:.75rem;background:#3b82f6;color:#fff;border:none;
         border-radius:8px;font-size:.9rem;cursor:pointer;font-weight:500}
  button:hover{background:#2563eb}
  .app{display:none;padding:1.5rem}
  header{display:flex;align-items:center;justify-content:space-between;margin-bottom:1.5rem}
  header h1{font-size:1.2rem;font-weight:600;color:#f8fafc}
  header span{font-size:.8rem;color:#64748b}
  .stats{display:grid;grid-template-columns:repeat(4,1fr);gap:1rem;margin-bottom:1.5rem}
  .stat{background:#1e293b;border-radius:10px;padding:1.2rem}
  .stat .val{font-size:2rem;font-weight:700;color:#f8fafc;line-height:1}
  .stat .lbl{font-size:.75rem;color:#64748b;margin-top:.3rem}
  .stat.danger .val{color:#f87171}
  .stat.warn   .val{color:#fb923c}
  .stat.ok     .val{color:#4ade80}
  .controls{display:flex;gap:.75rem;margin-bottom:1rem;align-items:center;flex-wrap:wrap}
  .search{flex:1;min-width:200px;padding:.6rem 1rem;background:#1e293b;
          border:1px solid #334155;border-radius:8px;color:#f8fafc;font-size:.85rem;outline:none}
  .filter-btn{padding:.5rem 1rem;background:#1e293b;border:1px solid #334155;
              border-radius:8px;color:#94a3b8;font-size:.8rem;cursor:pointer}
  .filter-btn.active{background:#3b82f6;border-color:#3b82f6;color:#fff}
  .count{font-size:.8rem;color:#64748b;margin-left:auto}
  table{width:100%;border-collapse:collapse;font-size:.85rem}
  thead tr{border-bottom:1px solid #1e293b}
  th{text-align:left;padding:.7rem .75rem;color:#64748b;font-weight:500;font-size:.75rem;
     text-transform:uppercase;letter-spacing:.5px}
  td{padding:.75rem;border-bottom:1px solid #1e293b;vertical-align:middle}
  tr:hover td{background:#1e293b22}
  .badge{display:inline-block;padding:.2rem .6rem;border-radius:20px;font-size:.72rem;font-weight:500}
  .badge.c{background:#fecaca22;color:#f87171;border:1px solid #f8717133}
  .badge.h{background:#fed7aa22;color:#fb923c;border:1px solid #fb923c33}
  .badge.m{background:#fef08a22;color:#facc15;border:1px solid #facc1533}
  .badge.l{background:#bbf7d022;color:#4ade80;border:1px solid #4ade8033}
  .email{color:#93c5fd;font-weight:500}
  .company{color:#e2e8f0}
  .dim{color:#475569;font-size:.8rem}
  .server-tags{display:flex;gap:.3rem;flex-wrap:wrap}
  .tag{background:#1e293b;border:1px solid #334155;border-radius:4px;
       padding:.1rem .4rem;font-size:.7rem;color:#94a3b8}
  .tag.danger{border-color:#f8717133;color:#f87171}
  .ciso-btn{padding:.3rem .7rem;border-radius:6px;font-size:.72rem;cursor:pointer;
            border:1px solid #3b82f6;color:#93c5fd;background:transparent}
  .ciso-btn:hover{background:#3b82f633}
  .ciso-sent{color:#4ade80;font-size:.75rem}
  .empty{text-align:center;padding:3rem;color:#475569}
  .refresh{font-size:.75rem;color:#64748b;cursor:pointer}
  .refresh:hover{color:#94a3b8}
  @media(max-width:768px){
    .stats{grid-template-columns:repeat(2,1fr)}
    table{font-size:.75rem}
    .server-tags{display:none}
  }
</style>
</head>
<body>

<!-- Login -->
<div class="login" id="loginView">
  <div class="login-box">
    <h1>🛡️ MCPGuard</h1>
    <p>Lead Dashboard</p>
    <input type="password" id="passInput" placeholder="Dashboard password" 
           onkeydown="if(event.key==='Enter')login()">
    <button onclick="login()">Sign in</button>
  </div>
</div>

<!-- App -->
<div class="app" id="appView">
  <header>
    <h1>🛡️ MCPGuard — Leads</h1>
    <span class="refresh" onclick="loadData()">↻ Refresh</span>
  </header>

  <!-- Stats -->
  <div class="stats">
    <div class="stat danger">
      <div class="val" id="sTotal">—</div>
      <div class="lbl">Total leads</div>
    </div>
    <div class="stat warn">
      <div class="val" id="sHigh">—</div>
      <div class="lbl">High / Critical risk</div>
    </div>
    <div class="stat ok">
      <div class="val" id="sCompanies">—</div>
      <div class="lbl">Unique companies</div>
    </div>
    <div class="stat">
      <div class="val" id="sAvg">—</div>
      <div class="lbl">Avg risk score</div>
    </div>
  </div>

  <!-- Controls -->
  <div class="controls">
    <input class="search" id="search" placeholder="Search email, company..." 
           oninput="renderTable()">
    <button class="filter-btn active" onclick="setFilter('all',this)">All</button>
    <button class="filter-btn" onclick="setFilter('high',this)">High risk ≥50</button>
    <button class="filter-btn" onclick="setFilter('ciso',this)">CISO pending</button>
    <span class="count" id="countLabel"></span>
  </div>

  <!-- Table -->
  <table>
    <thead>
      <tr>
        <th>Email</th>
        <th>Company</th>
        <th>Risk</th>
        <th>Servers</th>
        <th>OS</th>
        <th>Date</th>
        <th>CISO</th>
      </tr>
    </thead>
    <tbody id="tableBody"></tbody>
  </table>
</div>

<script>
let PASS = '';
let leads = [];
let filter = 'all';

function login() {
  PASS = document.getElementById('passInput').value;
  loadData();
}

async function loadData() {
  try {
    const [leadsRes, statsRes] = await Promise.all([
      fetch(`/api/leads?pass=${PASS}`),
      fetch(`/api/stats?pass=${PASS}`)
    ]);
    if (!leadsRes.ok) { alert('Wrong password'); return; }

    leads = await leadsRes.json();
    const stats = await statsRes.json();

    document.getElementById('loginView').style.display = 'none';
    document.getElementById('appView').style.display   = 'block';

    document.getElementById('sTotal').textContent     = stats.total_leads;
    document.getElementById('sHigh').textContent      = stats.high_risk;
    document.getElementById('sCompanies').textContent = stats.companies;
    document.getElementById('sAvg').textContent       = Math.round(stats.avg_score);

    renderTable();
  } catch(e) {
    alert('Connection error');
  }
}

function setFilter(f, btn) {
  filter = f;
  document.querySelectorAll('.filter-btn').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  renderTable();
}

function riskBadge(score) {
  if (score >= 80) return `<span class="badge c">Critical ${score}</span>`;
  if (score >= 50) return `<span class="badge h">High ${score}</span>`;
  if (score >= 20) return `<span class="badge m">Medium ${score}</span>`;
  return `<span class="badge l">Low ${score}</span>`;
}

function serverTags(lead) {
  try {
    const servers = typeof lead.servers_json === 'string'
      ? JSON.parse(lead.servers_json) : (lead.servers_json || []);
    return servers.slice(0,4).map(s => {
      const name = s.name || s;
      const danger = ['filesystem','postgres','mysql','docker','bash','shell'].some(d => name.includes(d));
      return `<span class="tag${danger?' danger':''}">${name}</span>`;
    }).join('');
  } catch { return ''; }
}

function renderTable() {
  const search = document.getElementById('search').value.toLowerCase();
  let filtered = leads.filter(l => {
    const matchSearch = !search ||
      l.email.toLowerCase().includes(search) ||
      (l.company||'').toLowerCase().includes(search) ||
      (l.company_domain||'').toLowerCase().includes(search);
    const matchFilter =
      filter === 'all'  ? true :
      filter === 'high' ? l.max_risk_score >= 50 :
      filter === 'ciso' ? !l.ciso_emailed && l.max_risk_score >= 50 :
      true;
    return matchSearch && matchFilter;
  });

  document.getElementById('countLabel').textContent = `${filtered.length} leads`;

  if (filtered.length === 0) {
    document.getElementById('tableBody').innerHTML =
      `<tr><td colspan="7"><div class="empty">No leads found</div></td></tr>`;
    return;
  }

  document.getElementById('tableBody').innerHTML = filtered.map(l => `
    <tr>
      <td class="email">${l.email}</td>
      <td>
        <div class="company">${l.company || l.company_domain || '—'}</div>
        <div class="dim">${l.company_domain || ''}</div>
      </td>
      <td>${riskBadge(l.max_risk_score)}</td>
      <td>
        <div class="server-tags">${serverTags(l)}</div>
        <div class="dim">${l.servers_count} servers</div>
      </td>
      <td class="dim">${l.os || '—'}</td>
      <td class="dim">${new Date(l.created_at).toLocaleDateString('en-GB',
        {day:'2-digit',month:'short',hour:'2-digit',minute:'2-digit'})}</td>
      <td>
        ${l.ciso_emailed
          ? '<span class="ciso-sent">✓ Sent</span>'
          : l.max_risk_score >= 50
            ? `<button class="ciso-btn" onclick="copyCisoEmail('${l.company_domain||''}','${l.email}')">
                Copy email
               </button>`
            : '<span class="dim">—</span>'
        }
      </td>
    </tr>
  `).join('');
}

function copyCisoEmail(domain, devEmail) {
  // מעתיק טמפלייט מוכן לCISO email
  const ciso = `ciso@${domain}`;
  const template = `To: ${ciso}
Subject: MCP security exposure found in your environment

Hi,

A developer at your organization (${devEmail}) scanned their MCP environment using our free tool.

We found high-risk MCP servers that are unprotected.

MCPGuard closes this gap in 5 minutes — mcpguard.io/install

Happy to show you a 20-min demo this week.

MCPGuard Team`;

  navigator.clipboard.writeText(template).then(() => {
    alert(`CISO email template copied!\n\nSend to: ${ciso}`);
  });
}

// Auto-refresh כל 30 שניות
setInterval(() => { if(PASS) loadData(); }, 30000);
</script>
</body>
</html>"#;
