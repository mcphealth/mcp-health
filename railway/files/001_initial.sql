CREATE TABLE IF NOT EXISTS leads (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email          TEXT NOT NULL UNIQUE,          -- UNIQUE נדרש לupsert
    name           TEXT,
    company        TEXT,
    company_domain TEXT,
    os             TEXT,
    servers_json   JSONB NOT NULL DEFAULT '[]',
    risk_json      JSONB NOT NULL DEFAULT '[]',
    max_risk_score INT   NOT NULL DEFAULT 0,
    servers_count  INT   NOT NULL DEFAULT 0,
    ciso_emailed   BOOLEAN DEFAULT FALSE,
    created_at     TIMESTAMPTZ DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_leads_domain ON leads(company_domain);
CREATE INDEX IF NOT EXISTS idx_leads_risk   ON leads(max_risk_score DESC);
CREATE INDEX IF NOT EXISTS idx_leads_date   ON leads(created_at DESC);
