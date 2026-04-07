-- Auto-generated articles from shrinkflation/content pipeline
CREATE TABLE IF NOT EXISTS articles (
    id BIGSERIAL PRIMARY KEY,
    slug TEXT UNIQUE NOT NULL,
    article_type TEXT NOT NULL, -- 'shrinkflation', 'weekly_drops', 'deal_alert', 'editorial'
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    body TEXT NOT NULL,
    schema_org JSONB,
    social_twitter TEXT,
    social_tiktok_script TEXT,
    social_reddit TEXT,
    image_url TEXT,
    canonical_url TEXT,
    published_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_articles_type ON articles(article_type, published_at DESC);
CREATE INDEX idx_articles_slug ON articles(slug);
CREATE INDEX idx_articles_published ON articles(published_at DESC) WHERE published_at IS NOT NULL;
