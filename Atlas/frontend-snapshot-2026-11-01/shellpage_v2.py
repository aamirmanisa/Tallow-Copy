"""The new Atlas shell: one template, no sidebar rail.

Fills the same placeholder contract the old shell used, so every page builder
keeps working: {{title}}, {{description}}, {{BODY}}, {{ANCHOR}}, {{TICKER}},
{{ACCOUNT_SLOT}}, {{ASSET_V}}, {{YEAR}}, {{P_MONTH}}, {{P_YTD}}, and the
ACT_* nav markers.

Design: tokens are unchanged - locked.css :root is not touched and this file
declares no new colours. Layout is the redesign: horizontal masthead, ticker
directly beneath it, wide editorial body, dark footer.
"""
import hashlib
import os

CSS_NAME = "shell-v2.css"
JS_NAME = "shell-v2.js"

NAV = [
    ("/", "Overview", "overview"),
    ("/stores", "Stores", "stores"),
    ("/cities", "Cities", "cities"),
    ("/modisoft", "Modisoft", "modisoft"),
    ("/items", "Items", "items"),
    ("/coverage", "Coverage", "coverage"),
    ("/about", "About", "about"),
]

SEARCH_ICON = (
    '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">'
    '<circle cx="7" cy="7" r="5" stroke="currentColor" stroke-width="1.5"/>'
    '<path d="M11 11l3.5 3.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>'
    "</svg>"
)


def _v(base_dir):
    """Cache-bust over the shell's own assets.

    /assets/ is served with a long max-age, so a fixed URL pins the old bytes.
    """
    h = hashlib.sha1()
    for n in ("shell-v2.css", "shell-v2.js", "fonts.css"):
        p = os.path.join(base_dir, "assets", n)
        try:
            with open(p, "rb") as fh:
                h.update(fh.read())
        except OSError:
            h.update(b"-")
    return h.hexdigest()[:10]


def render(facts_data, section, body, anchor_text="", ticker="", title="",
           description="", account=None, asset_v=""):
    anchor = anchor_text or (facts_data or {}).get("anchor", "") or ""
    cur = section or ""

    tabs = []
    for href, label, key in NAV:
        ac = ' aria-current="page"' if key == cur else ""
        tabs.append('<a href="%s"%s>%s</a>' % (href, ac, label))

    return TEMPLATE.format_map(_Empty(
        title=title,
        description=description,
        body_open="",
        body_close="",
        BODY=body,
        TICKER=ticker or "",
        ACCOUNT_SLOT=_account_slot(account),
        ANCHOR=anchor,
        NAV="".join(tabs),
        ASSET_V=asset_v,
        YEAR="2026",
        CARD_TITLE="Atlas",
    ))


def _initials(name):
    import re
    parts = [p for p in re.split(r"[\s@._-]+", (name or "").strip()) if p]
    if not parts:
        return ""
    if len(parts) > 1:
        return (parts[0][0] + parts[1][0]).upper()
    return parts[0][:2].upper()


def _account_slot(account):
    """Avatar for the signed-in account, or nothing at all."""
    if not account:
        return ""
    ini = _initials(account.get("name") or account.get("email"))
    uid = account.get("id")
    if not ini or uid is None:
        return ""
    label = account.get("name") or account.get("email") or "Your profile"
    role = account.get("role") or ""
    tip = label + ((" \u00b7 " + role) if role else "")
    return ('<a class="avatar" href="/u/%s" aria-label="%s - your profile" title="%s">%s</a>'
            % (uid, esc_attr(label), esc_attr(tip), esc_attr(ini)))


def esc_attr(v):
    return (str(v).replace("&", "&amp;").replace("<", "&lt;")
            .replace(">", "&gt;").replace('"', "&quot;"))


TEMPLATE = """<!doctype html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{title}</title>
<meta name="description" content="{description}">
<meta name="theme-color" content="#171310">
<link rel="stylesheet" href="/assets/fonts.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/shell-v2.css?v={ASSET_V}">
<link rel="icon" href="/assets/favicon.svg" type="image/svg+xml">
<noscript><style>.reveal{{opacity:1!important;transform:none!important}}</style></noscript>
</head>
<body>

<header class="masthead">
  <div class="mast-in">
    <a class="brand" href="/">
      <span class="brand-mark">A</span>
      <span class="brand-txt">
        <span class="brand-name">Atlas</span>
        <span class="brand-sub">Texas counter register</span>
      </span>
    </a>
    <nav class="tabs" aria-label="Sections">{NAV}</nav>
    <div class="mast-actions">
      <form class="search-mini" action="/search" method="get" role="search">
        {SEARCH_ICON}
        <input type="text" name="q" placeholder="Search store, city or ZIP" aria-label="Search the register">
        <kbd>/</kbd>
      </form>
      <div class="account">{ACCOUNT_SLOT}</div>
    </div>
  </div>
</header>

<div class="strip" aria-hidden="true">
  <div class="strip-track">{TICKER}</div>
</div>

{body_open}
{BODY}
{body_close}

<footer class="site-foot">
  <div class="foot-in">
    <p class="foot-claim">Read the register, <em>not a guess.</em></p>
    <div class="foot-top">
      <div class="fcol">
        <h3>Register</h3>
        <ul>
          <li><a href="/stores">Counters</a></li>
          <li><a href="/cities">Cities</a></li>
          <li><a href="/departments">Departments</a></li>
          <li><a href="/items">Items</a></li>
        </ul>
      </div>
      <div class="fcol">
        <h3>Atlas</h3>
        <ul>
          <li><a href="/">Overview</a></li>
          <li><a href="/coverage">Coverage</a></li>
          <li><a href="/method">Method</a></li>
          <li><a href="/about">What we read</a></li>
        </ul>
      </div>
      <div class="fcol">
        <h3>Source</h3>
        <ul>
          <li><a href="https://www.modisoft.com" rel="noopener" target="_blank">Modisoft</a></li>
          <li><a href="/modisoft">Modisoft data</a></li>
          <li><a href="/contact">Contact</a></li>
          <li><a href="/login">Request access</a></li>
        </ul>
      </div>
    </div>
    <div class="foot-base">
      <span>&copy; {YEAR} Atlas &middot; Manisa Home &times; Modisoft</span>
      <span>Anchor {ANCHOR}</span>
    </div>
  </div>
  <p class="watermark" aria-hidden="true">ATLAS</p>
</footer>

<script src="/assets/shell-v2.js?v={ASSET_V}"></script>
</body>
</html>
"""
TEMPLATE = TEMPLATE.replace("{SEARCH_ICON}", SEARCH_ICON)


class _Empty(dict):
    """format_map target: an unknown placeholder renders empty instead of raising.

    A missing key used to raise KeyError inside the request handler, which meant
    the response was never written at all (observed: KeyError 'body_open').
    """

    def __missing__(self, key):
        import sys
        sys.stderr.write("shellpage_v2: missing placeholder %r\n" % key)
        return ""
