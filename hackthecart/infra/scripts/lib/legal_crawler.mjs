const BOT_UA =
  process.env.HACKTHECART_BOT_UA ||
  "HackTheCartBot/1.0 (+https://hackthecart.com/bot; mailto:legal@hackthecart.app)";

const ROBOTS_CACHE_TTL_MS = 15 * 60 * 1000;
const DEFAULT_HOST_DELAY_MS = Number(process.env.HACKTHECART_DEFAULT_HOST_DELAY_MS || 1500);
const ENFORCE_ROBOTS =
  !["0", "false", "no"].includes(String(process.env.HACKTHECART_ENFORCE_ROBOTS || "1").toLowerCase());

const robotsCache = new Map();
const hostNextAllowedAt = new Map();

export const HACKTHECART_BOT_UA = BOT_UA;

export function crawlerHeaders(extra = {}) {
  return {
    "User-Agent": BOT_UA,
    Accept: "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-US,en;q=0.9",
    ...extra,
  };
}

function denyAuthHeaders(headers) {
  const lower = new Map(
    Object.entries(headers || {}).map(([k, v]) => [k.toLowerCase(), v])
  );

  const forbidden = ["authorization", "cookie", "x-api-key", "x-auth-token"];
  for (const key of forbidden) {
    if (lower.has(key)) {
      throw new Error(`crawler policy violation: auth header '${key}' is not allowed`);
    }
  }
}

export function assertNoLoginTarget(url) {
  const parsed = new URL(url);
  const path = parsed.pathname.toLowerCase();
  const blocked = ["/login", "/signin", "/account", "/checkout", "/cart", "/my-account"];
  for (const segment of blocked) {
    if (path.includes(segment)) {
      throw new Error(`crawler policy violation: login/account URL blocked: ${url}`);
    }
  }
}

function hostDelayMs(hostname) {
  const envKey = `HACKTHECART_HOST_DELAY_MS_${hostname.replace(/[^a-z0-9]/gi, "_").toUpperCase()}`;
  const v = Number(process.env[envKey] || DEFAULT_HOST_DELAY_MS);
  return Number.isFinite(v) && v > 0 ? v : DEFAULT_HOST_DELAY_MS;
}

export async function enforceHostRateLimit(url) {
  const hostname = new URL(url).hostname;
  const now = Date.now();
  const nextAllowed = hostNextAllowedAt.get(hostname) || now;
  if (nextAllowed > now) {
    await new Promise((resolve) => setTimeout(resolve, nextAllowed - now));
  }
  hostNextAllowedAt.set(hostname, Date.now() + hostDelayMs(hostname));
}

function parseRobotsTxt(rawText) {
  const lines = String(rawText || "").split(/\r?\n/);
  const groups = [];
  let currentAgents = [];
  let currentRules = [];

  for (const rawLine of lines) {
    const line = rawLine.split("#")[0].trim();
    if (!line) continue;

    const idx = line.indexOf(":");
    if (idx < 0) continue;
    const key = line.slice(0, idx).trim().toLowerCase();
    const value = line.slice(idx + 1).trim();

    if (key === "user-agent") {
      if (currentAgents.length && currentRules.length) {
        groups.push({ agents: currentAgents, rules: currentRules });
        currentRules = [];
      }
      currentAgents.push(value.toLowerCase());
      continue;
    }

    if (key === "allow" || key === "disallow") {
      if (!currentAgents.length) continue;
      currentRules.push({ type: key, path: value || "/" });
    }
  }

  if (currentAgents.length) {
    groups.push({ agents: currentAgents, rules: currentRules });
  }

  return groups;
}

function matchRobotsGroup(groups, botUa) {
  const ua = botUa.toLowerCase();
  let selected = null;
  let selectedLen = -1;

  for (const g of groups) {
    for (const agent of g.agents) {
      const token = agent.trim();
      if (!token) continue;
      if (token === "*" || ua.includes(token)) {
        const len = token === "*" ? 0 : token.length;
        if (len > selectedLen) {
          selected = g;
          selectedLen = len;
        }
      }
    }
  }

  if (!selected) {
    selected = groups.find((g) => g.agents.some((a) => a.trim() === "*")) || null;
  }

  return selected;
}

function pathAllowedByRules(pathname, rules) {
  if (!rules || rules.length === 0) return true;

  let winner = null;
  for (const rule of rules) {
    const rulePath = rule.path || "";
    if (rulePath === "") continue;
    if (pathname.startsWith(rulePath)) {
      if (!winner || rulePath.length > winner.path.length) {
        winner = rule;
      }
    }
  }

  if (!winner) return true;
  return winner.type === "allow";
}

async function fetchRobots(origin, fetchImpl = fetch) {
  const cached = robotsCache.get(origin);
  const now = Date.now();
  if (cached && now - cached.fetchedAt < ROBOTS_CACHE_TTL_MS) {
    return cached;
  }

  try {
    const resp = await fetchImpl(`${origin}/robots.txt`, {
      headers: crawlerHeaders(),
      redirect: "follow",
    });

    if (!resp.ok) {
      const miss = { ok: false, groups: [], fetchedAt: now };
      robotsCache.set(origin, miss);
      return miss;
    }

    const raw = await resp.text();
    const parsed = { ok: true, groups: parseRobotsTxt(raw), fetchedAt: now };
    robotsCache.set(origin, parsed);
    return parsed;
  } catch {
    const miss = { ok: false, groups: [], fetchedAt: now };
    robotsCache.set(origin, miss);
    return miss;
  }
}

export async function assertRobotsAllowed(url, fetchImpl = fetch) {
  if (!ENFORCE_ROBOTS) return;

  const target = new URL(url);
  const robots = await fetchRobots(target.origin, fetchImpl);
  if (!robots.ok) return;

  const group = matchRobotsGroup(robots.groups, BOT_UA);
  if (!group) return;

  const allowed = pathAllowedByRules(target.pathname, group.rules);
  if (!allowed) {
    throw new Error(`crawler policy violation: robots.txt disallows ${url}`);
  }
}

export async function enforceCrawlPolicy(url, options = {}) {
  assertNoLoginTarget(url);
  denyAuthHeaders(options.headers || {});
  await assertRobotsAllowed(url, options.fetchImpl || fetch);
  await enforceHostRateLimit(url);
}
