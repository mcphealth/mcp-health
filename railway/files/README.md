# MCPGuard — Lead Backend

Railway service that receives scan data from mcp-health binary
and displays a lead dashboard.

## Deploy to Railway

```bash
# 1. Install Railway CLI
npm install -g @railway/cli

# 2. Login
railway login

# 3. Create project
railway init

# 4. Add PostgreSQL
railway add --plugin postgresql

# 5. Set env vars
railway variables set DASHBOARD_PASS=your_secret_password

# 6. Deploy
railway up
```

## Environment Variables

| Variable       | Description                    | Required |
|---------------|-------------------------------|---------|
| DATABASE_URL  | PostgreSQL URL (auto-set by Railway) | Yes |
| DASHBOARD_PASS | Password for dashboard login   | Yes     |
| PORT          | Server port (default: 3000)    | No      |

## Endpoints

| Endpoint          | Method | Description              |
|------------------|--------|--------------------------|
| /                | GET    | Dashboard UI             |
| /health          | GET    | Health check             |
| /report          | POST   | Receive scan data        |
| /api/leads?pass= | GET    | JSON list of leads       |
| /api/stats?pass= | GET    | Summary statistics       |

## Dashboard

Open your Railway URL in browser.
Enter the DASHBOARD_PASS to view leads.

Features:
- Total leads, high-risk count, unique companies
- Search by email / company
- Filter by risk level
- One-click CISO email template copy
- Auto-refresh every 30 seconds
