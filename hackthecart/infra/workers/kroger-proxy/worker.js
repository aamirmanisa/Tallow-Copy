// Cloudflare Worker — Kroger API Proxy
// Hides your IP + credentials from Kroger. They see Cloudflare's IP.
// Deploy: wrangler deploy
// Call:   https://kroger-proxy.<your-subdomain>.workers.dev/products?filter.term=milk&filter.locationId=03400397&filter.limit=50

const CLIENT_ID = "" /* REDACTED: set from the worker environment binding */;
const CLIENT_SECRET = "" /* REDACTED: set from the worker environment binding */;
const KROGER_API = 'https://api.kroger.com';

let cachedToken = null;
let tokenExpiry = 0;

async function getToken() {
  if (cachedToken && Date.now() < tokenExpiry) return cachedToken;

  const auth = btoa(`${CLIENT_ID}:${CLIENT_SECRET}`);
  const resp = await fetch(`${KROGER_API}/v1/connect/oauth2/token`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/x-www-form-urlencoded',
      'Authorization': `Basic ${auth}`,
    },
    body: 'grant_type=client_credentials&scope=product.compact',
  });

  const data = await resp.json();
  cachedToken = data.access_token;
  // Kroger tokens last 30 min, cache for 25
  tokenExpiry = Date.now() + 25 * 60 * 1000;
  return cachedToken;
}

export default {
  async fetch(request) {
    const url = new URL(request.url);

    // Health check
    if (url.pathname === '/' || url.pathname === '/health') {
      return new Response(JSON.stringify({ status: 'ok', service: 'kroger-proxy' }), {
        headers: { 'Content-Type': 'application/json' },
      });
    }

    // Proxy any path to Kroger API
    // e.g. /products?filter.term=milk → api.kroger.com/v1/products?filter.term=milk
    let krogerPath = url.pathname;
    if (!krogerPath.startsWith('/v1/')) {
      krogerPath = '/v1' + krogerPath;
    }

    try {
      const token = await getToken();
      const krogerUrl = `${KROGER_API}${krogerPath}${url.search}`;

      const resp = await fetch(krogerUrl, {
        headers: {
          'Authorization': `Bearer ${token}`,
          'Accept': 'application/json',
        },
      });

      // If 401, refresh token and retry once
      if (resp.status === 401) {
        cachedToken = null;
        tokenExpiry = 0;
        const newToken = await getToken();
        const retry = await fetch(krogerUrl, {
          headers: {
            'Authorization': `Bearer ${newToken}`,
            'Accept': 'application/json',
          },
        });
        const body = await retry.text();
        return new Response(body, {
          status: retry.status,
          headers: {
            'Content-Type': 'application/json',
            'Access-Control-Allow-Origin': '*',
            'X-Kroger-Proxy': 'cf-worker',
          },
        });
      }

      const body = await resp.text();
      return new Response(body, {
        status: resp.status,
        headers: {
          'Content-Type': 'application/json',
          'Access-Control-Allow-Origin': '*',
          'X-Kroger-Proxy': 'cf-worker',
        },
      });
    } catch (e) {
      return new Response(JSON.stringify({ error: e.message }), {
        status: 500,
        headers: { 'Content-Type': 'application/json' },
      });
    }
  },
};
