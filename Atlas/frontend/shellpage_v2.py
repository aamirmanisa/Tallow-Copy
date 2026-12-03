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
import json
import os

CSS_NAME = "shell-v2.css"
JS_NAME = "shell-v2.js"

# (href, label, key, short) — `short` is the label used when the strip is too narrow for all
# seven full names. Measured at 553px: full labels need 469px in a 363px strip, so the names
# have to shrink, not only scroll. Keep a short label recognisable: no abbreviations that read
# as a different word.
# (href, label, key, short) — `short` is used when the strip cannot fit all seven full names.
# Measured at 553px: full labels need 469px in a 363px strip. Shrinking the four longest names
# to fit is the difference between a strip that scrolls and a strip that is complete.
# Every short form stays unambiguous: no two sections abbreviate to the same string, and none
# reads as a different section. The full name stays in aria-label, so assistive tech is unaffected.
# Held out of the header on the owner's instruction (2026-11-04). The routes,
# the templates and the section keys are all unchanged and still live:
#   ("/", "Overview", "overview", "Overview")  - the logo links here instead
#   ("/modisoft", "Modisoft", "modisoft", "Modi")
NAV = [
    ("/stores", "Stores", "stores", "Stores"),
    ("/cities", "Cities", "cities", "Cities"),
    ("/coverage", "Coverage", "coverage", "Cov"),
    ("/map", "Map", "map", "Map"),
    ("/about", "About", "about", "About"),
]

SEARCH_ICON = (
    '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">'
    '<circle cx="7" cy="7" r="5" stroke="currentColor" stroke-width="1.5"/>'
    '<path d="M11 11l3.5 3.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>'
    "</svg>"
)


# Share sheet markup.
#
# Injected at module level rather than through format_map so that no brace in
# this block can ever be read as a placeholder, and so no per-request parsing
# cost is added. The icons are inline SVG (no icon font, no sprite fetch) and
# every handler is attached in share.js, never as an inline attribute, because
# the site's CSP has no 'unsafe-inline'.
SHEET = """
<div class="share-scrim" id="share-scrim" hidden></div>
<div class="share-sheet" id="share-sheet" role="dialog" aria-modal="true"
     aria-labelledby="share-title" aria-hidden="true">
  <div class="share-grab" aria-hidden="true"></div>
  <div class="share-head">
    <p class="share-eyebrow" id="share-title">Share this page</p>
    <button type="button" class="share-close" id="share-close" aria-label="Close share menu">
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" stroke="currentColor"
              stroke-width="1.6" stroke-linecap="round"/>
      </svg>
    </button>
  </div>
  <div class="share-card" id="share-card">
    <div class="share-card-preview">
      <span class="share-card-mark" aria-hidden="true">A</span>
      <p class="share-card-kicker">Texas counter register</p>
      <p class="share-card-title" id="share-card-title">Every counter, every till. <em>one living record.</em></p>
      <p class="share-card-dest" id="share-card-dest"></p>
    </div>
    <div class="share-card-body">
      <label class="share-card-lbl" for="share-msg">Add a message</label>
      <input type="text" class="share-card-msg" id="share-msg" maxlength="140"
             placeholder="Say why you are sending it" autocomplete="off">
    </div>
  </div>

  <div class="share-actions">
    <button type="button" class="share-send" id="share-send">Send link</button>
    <button type="button" class="share-send-copy" id="share-copy-top">Copy</button>
  </div>
  <p class="share-url" id="share-url"></p>

  <div class="share-grid">
    <button type="button" class="share-opt" data-share="native">
      <span class="share-ico share-ico-native" aria-hidden="true">
        <svg width="19" height="19" viewBox="0 0 20 20" fill="none">
          <path d="M10 2.2v9.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
          <path d="M6.6 5.5 10 2.2l3.4 3.3" stroke="currentColor" stroke-width="1.6"
                stroke-linecap="round" stroke-linejoin="round"/>
          <path d="M4 10v6.1a1.4 1.4 0 0 0 1.4 1.4h9.2a1.4 1.4 0 0 0 1.4-1.4V10"
                stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
        </svg>
      </span>
      <span class="share-lbl">Share</span>
    </button>

    <button type="button" class="share-opt" data-share="copy">
      <span class="share-ico share-ico-copy" aria-hidden="true">
        <svg width="19" height="19" viewBox="0 0 20 20" fill="none">
          <rect x="7" y="7" width="9.2" height="9.2" rx="2.1"
                stroke="currentColor" stroke-width="1.6"/>
          <path d="M12.6 4.6H5.4A2.1 2.1 0 0 0 3.3 6.7v7.2"
                stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
        </svg>
      </span>
      <span class="share-lbl" id="share-copy-lbl">Copy link</span>
    </button>

    <button type="button" class="share-opt" data-share="whatsapp">
      <span class="share-ico share-ico-wa" aria-hidden="true">
        <svg width="19" height="19" viewBox="0 0 20 20" fill="currentColor">
          <path d="M10 2.4a7.5 7.5 0 0 0-6.4 11.4L2.4 17.6l3.9-1.1A7.5 7.5 0 1 0 10 2.4zm0 1.4a6.1 6.1 0 1 1-3.1 11.35l-.28-.16-2.3.65.65-2.24-.17-.29A6.1 6.1 0 0 1 10 3.8zm-2.3 2.9c-.15 0-.4.05-.6.28-.2.23-.78.76-.78 1.86s.8 2.16.91 2.31c.11.15 1.55 2.6 3.78 3.54 1.85.78 2.23.63 2.63.59.4-.04 1.3-.53 1.48-1.05.18-.51.18-.95.13-1.04-.05-.09-.2-.15-.42-.26-.22-.11-1.3-.64-1.5-.71-.2-.08-.35-.11-.5.11-.15.22-.57.72-.7.87-.13.15-.26.17-.48.06-.22-.11-.93-.34-1.77-1.09-.65-.58-1.09-1.3-1.22-1.52-.13-.22-.01-.34.1-.45.1-.1.22-.26.33-.39.11-.13.15-.22.22-.37.07-.15.04-.28-.02-.39-.06-.11-.5-1.2-.68-1.64-.18-.43-.36-.37-.5-.38h-.44z"/>
        </svg>
      </span>
      <span class="share-lbl">WhatsApp</span>
    </button>

    <button type="button" class="share-opt" data-share="sms">
      <span class="share-ico share-ico-sms" aria-hidden="true">
        <svg width="19" height="19" viewBox="0 0 20 20" fill="none">
          <path d="M3.2 4.6h13.6v9.1H9.4L5.2 16.4v-2.7H3.2z"
                stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/>
        </svg>
      </span>
      <span class="share-lbl">Message</span>
    </button>

    <button type="button" class="share-opt" data-share="email">
      <span class="share-ico share-ico-mail" aria-hidden="true">
        <svg width="19" height="19" viewBox="0 0 20 20" fill="none">
          <rect x="2.8" y="4.6" width="14.4" height="10.8" rx="2"
                stroke="currentColor" stroke-width="1.6"/>
          <path d="M3.4 5.8 10 11l6.6-5.2" stroke="currentColor" stroke-width="1.6"
                stroke-linecap="round" stroke-linejoin="round"/>
        </svg>
      </span>
      <span class="share-lbl">Email</span>
    </button>
  </div>

  <p class="share-status" id="share-status" role="status" aria-live="polite"></p>
</div>
"""


def _v(base_dir, names=None):
    """Cache-bust over the shell's own assets.

    /assets/ is served with a long max-age, so a fixed URL pins the old bytes.

    `names` lets a route-scoped group (map.css + the filters stylesheet) hash only its own
    bytes, so its ?v= moves with its files and not with the shell's (fleet 2026-11-19 C4).
    """
    h = hashlib.sha1()
    for n in (names if names is not None else ("shell-v2.css", "shell-v2.js", "fonts.css",
              "locked.css", "locked.js", "acct-menu.css", "acct-menu.js",
              "ticker-pause.js", "atlas-motion.css", "atlas-motion.js",
              "share.css", "share.js", "mob-search.js",
              # The single bundle the shell now loads. The eight module files it was built
              # from are still on disk but no longer requested by any page, so they are not
              # hashed here -- including them would rotate ?v= over bytes nobody fetches.
              "shell-v2.bundle.js",
              "nav-fix.css", "nav-labels.css", "nav-active.js", "audit-fixes.css",
              # map.css and map/atlas-map-filters.css used to be listed here. They are
              # route-scoped (only /map loads them), so including them in the SHELL basket
              # tied every page's ?v= to a map stylesheet: a map CSS edit rotated the cache
              # key of fonts.css/shell-v2.css site-wide, and a shell edit rotated the map's.
              # They are hashed by _route_css()'s own asset_v instead (fleet 2026-11-19 C4).
              # 2026-11-06: the /stores sort, filter, chip and sticky-header rules live
              # here and were never linked by this shell - the rules shipped but the page
              # never loaded them. Listed so its ?v= moves with every edit.
              "atlas-utils.css",
              # 2026-11-06: templates/contact.html is the only page that loads these two,
              # and it loaded them with no ?v= at all, so they came back
              # "private, no-cache" + cf-cache-status BYPASS while every other asset was
              # immutable with a build hash. The page also renders inside THIS shell, so
              # the hash is the one lever this file owns over them. Listing them here
              # keeps their ?v= in lockstep with the rest of the shell's assets.
              "support-chat.css", "support-chat.js")):
        p = os.path.join(base_dir, "assets", n)
        try:
            with open(p, "rb") as fh:
                h.update(fh.read())
        except OSError:
            h.update(b"-")
    return h.hexdigest()[:10]


def render(facts_data, section, body, anchor_text="", ticker="", title="",
           description="", account=None, asset_v="", canonical="", status=200,
           base_dir=None):
    anchor = anchor_text or (facts_data or {}).get("anchor", "") or ""
    cur = section or ""

    tabs = []
    menu_links = []
    for href, label, key, short in NAV:
        ac = ' aria-current="page"' if key == cur else ""
        # Both spans are always emitted; CSS decides which one is shown. aria-label carries
        # the full name so the abbreviation never becomes the accessible name.
        if short and short != label:
            tabs.append(
                '<a href="%s"%s aria-label="%s"><span class="t-full">%s</span>'
                '<span class="t-short">%s</span></a>'
                % (href, ac, label, label, short))
        else:
            tabs.append('<a href="%s"%s>%s</a>' % (href, ac, label))
        # The drawer always shows the FULL label: it has a whole row per section, so there
        # is no width pressure and no reason to abbreviate. Same NAV list, so the two can
        # never disagree about which sections exist or where they point.
        menu_links.append(
            '<a href="%s"%s><span class="sec-menu-dot" aria-hidden="true"></span>'
            '<span class="sec-menu-lbl">%s</span></a>' % (href, ac, label))

    return TEMPLATE.format_map(_Empty(
        title=title,
        description=description,
        body_open="",
        body_close="",
        BODY=body,
        TICKER=ticker or "",
        ACCOUNT_SLOT=_account_slot(account),
        ANCHOR=anchor,
        OG_BLOCK=_og_block(title, description,
                           # A 404 is not a page that exists, so it must not claim one:
                           # app.py renders it with handler=None and canonical_url() then
                           # returns the site root, which would assert that every broken URL
                           # this site ever emits is a duplicate of the homepage. No status
                           # >= 400 page gets a canonical (and, already, no og:url).
                           "" if int(status) >= 400 else canonical),
        NAV="".join(tabs),
        MENU_LINKS="".join(menu_links),
        # Item 15 (2026-11-06): a 404 must not be indexed, and until now nothing said so.
        # The canonical/og:url suppression above is handled by callers; this is the belt
        # for every status >= 400 that comes through here, including ones that pass a
        # canonical by mistake. Empty on every 2xx/3xx page, so no other page changes.
        ROBOTS=('<meta name="robots" content="noindex">' if int(status) >= 400 else ""),
        ASSET_V=asset_v,
        # Its own token: /assets/ is served max-age=86400 immutable, so the two
        # type-ahead files need a hash that moves when THEY change, not one tied to the
        # shell bundle. Without this the format_map default would emit an empty string
        # and every browser would keep the first version it ever fetched.
        SG_V=_v(base_dir or os.path.dirname(os.path.abspath(__file__)),
                ["minisearch.js", "search-suggest.js"]),
        ROUTE_CSS=_route_css(cur, asset_v, base_dir),
        FONT_PRELOAD=_font_preload(cur),
        YEAR="2026",
        CARD_TITLE="Atlas",
        # Street View removed 2026-12-01: nothing on any page loads the Maps JS API now,
        # so the browser key is no longer emitted at all. Keeping it out of the HTML is the
        # point — a key that no consumer needs should not appear in a served document.
        GMAPS_KEY="",
        SEC_KEY=cur,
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
    tfa = "On" if account.get("totp_enabled") else "Off"
    admin = ('<a class="acct-m-item" role="menuitem" href="/admin">Admin console</a>'
             if role in ("admin", "owner") else "")
    # Server-rendered menu: CSP script-src 'self' blocks inline script, and a client-built
    # menu could not paint until a fetch resolved. The button keeps .avatar.
    return ('<div class="acct-m">'
            '<button class="avatar acct-m-btn" type="button" id="acctMenuBtn" '
            'aria-haspopup="menu" aria-expanded="false" aria-controls="acctMenu" '
            'aria-label="%s - account menu" title="%s">%s</button>'
            '<div class="acct-m-panel" id="acctMenu" role="menu" hidden>'
            '<div class="acct-m-head"><span class="acct-m-ini" aria-hidden="true">%s</span>'
            '<span class="acct-m-id"><b>%s</b><small>%s</small></span></div>'
            '<a class="acct-m-item" role="menuitem" href="/u/%s">Your profile</a>'
            '<a class="acct-m-item" role="menuitem" href="/account">Security &amp; two-factor'
            '<span class="acct-m-tag">%s</span></a>'
            '%s'
            '<a class="acct-m-item acct-m-out" role="menuitem" href="/auth/logout">Sign out</a>'
            '</div></div>'
            % (esc_attr(label), esc_attr(tip), esc_attr(ini),
               esc_attr(ini), esc_attr(label), esc_attr(role or ""), uid, tfa, admin))


def esc_attr(v):
    return (str(v).replace("&", "&amp;").replace("<", "&lt;")
            .replace(">", "&gt;").replace('"', "&quot;"))


SITE_NAME = "Atlas · Texas counter register"


def _og_block(title, description, canonical):
    """Open Graph + Twitter card tags for the head.

    Bug 5 (2026-11-01): the site shipped no Open Graph tags at all, so a shared link
    rendered as a bare URL with no title or summary. Values are the page's own title
    and description, escaped for a double-quoted attribute (the same esc_attr used for
    aria/title elsewhere in this shell).

    og:image is the one asset in the head that leaves the session gate: a platform's
    link unfurler (Facebook, X, LinkedIn, Slack) fetches it with no cookie, so it is
    served from the only paths atlas-auth answers unauthenticated for this purpose.
    Dimensions are declared so the platforms do not have to probe the file.
    """
    # title/description reach this function already escaped: page() calls
    # Escaping again double-encoded every ampersand ("Homes &amp;amp; Communities"),
    # so they are used as-is here. canonical is a URL this module builds itself and
    # is escaped locally.
    t = title or esc_attr(SITE_NAME)
    d = description or ""
    SITE_ORIGIN = "https://atlas.manisahome.com"
    tags = [
        '<meta property="og:site_name" content="%s">' % esc_attr(SITE_NAME),
        '<meta property="og:type" content="website">',
        '<meta property="og:title" content="%s">' % t,
    ]
    if d:
        tags.append('<meta property="og:description" content="%s">' % d)
    if canonical:
        tags.append('<meta property="og:url" content="%s">' % esc_attr(canonical))
        # SEO 2026-11-06: the site shipped no <link rel="canonical"> at all - site-wide,
        # zero. canonical_url() in app.py only ever fed og:url, so the tag was never
        # emitted and the duplicate page pairs (/sku = /items, /trades = /segments) each
        # competed with their twin for the same queries. Emitted from the SAME value as
        # og:url, immediately after it, so the two can never name different URLs. Omitted
        # whenever there is no canonical URL, which is how the 404 page (and any offline
        # render) ships no tag rather than pointing at the site root.
        tags.append('<link rel="canonical" href="%s">' % esc_attr(canonical))
    tags.append('<meta name="twitter:card" content="summary_large_image">')
    tags.append('<meta name="twitter:title" content="%s">' % t)
    if d:
        tags.append('<meta name="twitter:description" content="%s">' % d)
    tags.append('<meta property="og:image" content="%s/assets/og-atlas.png">' % SITE_ORIGIN)
    tags.append('<meta property="og:image:width" content="1200">')
    tags.append('<meta property="og:image:height" content="630">')
    tags.append('<meta property="og:image:type" content="image/png">')
    tags.append('<meta property="og:image:alt" content="Atlas — Texas counter register">')
    tags.append('<meta name="twitter:image" content="%s/assets/og-atlas.png">' % SITE_ORIGIN)
    tags.append('<meta name="twitter:image:alt" content="Atlas — Texas counter register">')
    return "\n".join(tags)


# Route-scoped stylesheets. map.css (18.6 KB) and map/atlas-map-filters.css (15.4 KB) were
# linked on EVERY page, including home, /stores and /store/*, which render no map markup at
# all (measured: zero .map-* classes in any non-/map page). Loading them route-scoped removes
# 34 KB from the critical path of every page that is not a map.
#
# atlas-utils.css is NOT route-scoped: it carries the /stores sort/filter/chip rules but it
# also redeclares :root tokens and the .card/.tw grid utilities, so the homepage still needs
# it. Splitting THAT file is a separate job with its own diff; this change does not touch it.
# Font preload, homepage only.
#
# The three <link rel=preload> tags used to be emitted on every route, which fetched all three
# faces twice on a page that renders only one of them (measured: 3 "css"-type duplicate
# requests and 160 KB of fonts for a homepage whose display face is Fraunces alone). The
# reason they were global is recorded in the template comment: the homepage was discovering
# its woff2s only after fonts.css parsed (LCP 4,328 ms, 2026-11-01). So the preload stays
# where it was measured to matter and nowhere else.
#
# Which faces: the homepage paints all three families (--font-display Fraunces at weight 600,
# --font-ui Bricolage Grotesque at 400/500/600, --font-mono DM Mono at 400), read from the
# `font:` declarations in shell-v2.css rather than guessed.
#
# The URLs are the LATIN subset of each, taken from fonts.css by unicode-range U+0000-00FF.
# Fraunces is preloaded in ROMAN only: the display face on this site is set at font-weight 600
# in the `normal` style throughout, and the previous list preloaded the *italic* latin file,
# so the face the page actually painted was not the one being fetched early.
_FONT_LATIN = {
    "fraunces": "assets/fonts/6NU78FyLNQOQZAnv9bYEvDiIdE9Ea92uemAk_WBq8U_9v0c2Wa0KxC9TeA.woff2",
    "bricolage": "assets/fonts/3y9K6as8bTXq_nANBjzKo3IeZx8z6up5BeSl9D4dj_x9PpZBMlGIInE.woff2",
    "mono": "assets/fonts/aFTU7PB1QTsUX8KYthqQBA.woff2",
}


_HOME_SECTIONS = frozenset(("", "overview"))


def _font_preload(section):
    # The caller's `section` is the ACT_* nav key; the homepage passes "" or "overview"
    # depending on route. Keying off facts_data["section_key"] was wrong: that key is not
    # part of the facts contract, so the preload would have silently vanished everywhere —
    # a fix that reports success and removes the optimisation is not a fix.
    if (section or "") not in _HOME_SECTIONS:
        return ""
    return "\n".join(
        '<link rel="preload" href="/%s" as="font" type="font/woff2" crossorigin>' % path
        for path in _FONT_LATIN.values())

_MAP_SECTIONS = frozenset(("map",))


def _route_css(section, asset_v, base_dir=None):
    """Stylesheet tags that differ by route. Always includes atlas-utils.css.

    The map stylesheets carry their OWN content hash (fleet 2026-11-19 C4). They are
    loaded by /map alone, so folding them into the shell basket made every other page's
    ?v= move when a map stylesheet changed -- and left the map's ?v= moving when the
    shell changed. Both directions are wrong; each file group should key its own bytes.
    """
    out = ['<link rel="stylesheet" href="/assets/atlas-utils.css?v=%s">' % asset_v]
    if section in _MAP_SECTIONS:
        mv = _v(base_dir, ("map.css", "map/atlas-map-filters.css",
                           "map/atlas-heat.css")) if base_dir else asset_v
        out += ['<link rel="stylesheet" href="/assets/map.css?v=%s">' % mv,
                '<link rel="stylesheet" href="/assets/map/atlas-map-filters.css?v=%s">' % mv,
                '<link rel="stylesheet" href="/assets/map/atlas-heat.css?v=%s">' % mv]
    return "\n".join(out)


TEMPLATE = """<!doctype html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{title}</title>
<meta name="description" content="{description}">
<meta name="theme-color" content="#171310">
{ROBOTS}
{OG_BLOCK}
<!-- The homepage is the only page that renders display + UI + mono type, and it was
     discovering its woff2 files only after fonts.css parsed (measured LCP 4,328 ms,
     2026-11-01). These are the exact three subsets the page fetches, observed on the wire. -->
{FONT_PRELOAD}
<link rel="stylesheet" href="/assets/fonts.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/shell-v2.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/nav-fix.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/nav-labels.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/audit-fixes.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/acct-menu.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/atlas-motion.css?v={ASSET_V}">
<link rel="stylesheet" href="/assets/share.css?v={ASSET_V}">
{ROUTE_CSS}
<link rel="icon" href="/assets/favicon.ico" sizes="any">
<link rel="icon" href="/assets/favicon.svg" type="image/svg+xml">
<link rel="icon" type="image/png" sizes="32x32" href="/assets/favicon-32.png">
<link rel="icon" type="image/png" sizes="192x192" href="/assets/favicon-192.png">
<link rel="icon" type="image/png" sizes="48x48" href="/assets/favicon-48.png">
<link rel="apple-touch-icon" sizes="180x180" href="/assets/apple-touch-icon.png">
<link rel="manifest" href="/assets/site.webmanifest">
<meta name="theme-color" content="#171310">
<noscript><style>.reveal{{opacity:1!important;transform:none!important}}</style></noscript>
</head>
<body>
<a class="skip" href="#main">Skip to content</a>

<header class="masthead" data-sec="{SEC_KEY}">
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
      <form class="search-mini" action="/search" method="get" role="search" data-sg data-sg-index="/api/sg-index">
        {SEARCH_ICON}
        <input type="text" name="q" placeholder="Search store, city or ZIP" aria-label="Search the register" autocomplete="off" enterkeyhint="search" spellcheck="false">
        <kbd>/</kbd>
      </form>
      <!-- Share is a real button, not a link: it opens a sheet and never
           navigates. Hidden from desktop widths by CSS only, so the markup is
           identical at every size and needs no JS to appear. -->
      <button type="button" class="share-btn" id="share-open"
              aria-label="Share this page" aria-haspopup="dialog" aria-expanded="false"
              aria-controls="share-sheet">
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path d="M8 1.6v8.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
          <path d="M5.1 4.5 8 1.6l2.9 2.9" stroke="currentColor" stroke-width="1.5"
                stroke-linecap="round" stroke-linejoin="round"/>
          <path d="M3.2 8.4v4.6a1.2 1.2 0 0 0 1.2 1.2h7.2a1.2 1.2 0 0 0 1.2-1.2V8.4"
                stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
        </svg>
        <span>Share</span>
      </button>
      <!-- Section menu. Inside .mast-actions and before the account button, because `order`
           cannot interleave a sibling into this cluster (measured, see shell-v2.css ~995).
           44x44 to match Search and the avatar; Share stays at its own width. -->
      <button type="button" class="menu-btn" id="menu-open"
              aria-label="Open section menu" aria-haspopup="dialog" aria-controls="section-menu"
              aria-expanded="false">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M4 7h16M4 12h16M4 17h16" stroke="currentColor" stroke-width="1.9"
                stroke-linecap="round"/>
        </svg>
      </button>
      <button type="button" class="mob-search-btn" id="mob-search-open"
              aria-label="Search the register" aria-controls="mob-search-panel" aria-expanded="false">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <circle cx="11" cy="11" r="7" stroke="currentColor" stroke-width="1.9"/>
          <path d="M21 21l-4.3-4.3" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>
        </svg>
      </button>
      <div class="account">{ACCOUNT_SLOT}</div>
    </div>
  </div>

  <!-- Mobile search sheet. Opens from the centred icon in the masthead and posts
       to the same /search endpoint every other search box uses, so there is one
       search system with several doors, not several systems. -->
  <div class="mob-search-panel" id="mob-search-panel" role="dialog" aria-modal="true"
       aria-label="Search the register" hidden>
    <form class="mob-search-form" action="/search" method="get" role="search" data-sg data-sg-index="/api/sg-index">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true">
        <circle cx="11" cy="11" r="7" stroke="currentColor" stroke-width="1.9"/>
        <path d="M21 21l-4.3-4.3" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>
      </svg>
      <input type="search" name="q" id="mob-search-input"
             placeholder="Store, street, city or ZIP" aria-label="Search the register"
             autocomplete="off" enterkeyhint="search" spellcheck="false">
      <button type="button" class="mob-search-close" id="mob-search-close">Close</button>
    </form>
  </div>

</header>

<div class="strip" aria-hidden="true">
  <div class="strip-track">{TICKER}</div>
</div>

<!-- Section menu drawer. DELIBERATELY OUTSIDE <header>.

     .masthead carries backdrop-filter: blur(14px). A backdrop-filter makes an
     element a containing block for its fixed-position descendants, so a
     position:fixed drawer placed inside the header is confined to the HEADER's
     box, not the viewport (measured: drawer rendered at top:-431px, 495px tall,
     bottom:64px — i.e. entirely above the screen). Moving it to <body> is the
     fix; the alternative, dropping the header's blur, would be a design change.

     Rows are built from {MENU_LINKS} in render(), from the same NAV list as the
     tab strip, so the drawer and the tabs can never disagree about what exists. -->
<div class="sec-menu-scrim" id="section-menu-scrim" hidden></div>
<div class="sec-menu" id="section-menu" role="dialog" aria-modal="true"
     aria-label="Sections" hidden>
  <div class="sec-menu-grab" aria-hidden="true"></div>
  <div class="sec-menu-head">
    <p class="sec-menu-title" id="sec-menu-title">Sections</p>
    <button type="button" class="sec-menu-close" id="menu-close" aria-label="Close menu">&times;</button>
  </div>
  <nav class="sec-menu-list" aria-label="All sections">{MENU_LINKS}</nav>
</div>

<!-- A11Y 2026-11-01 (F1): the primary content region is a <main id="main"> landmark and
     the skip link at the top of <body> targets it. tabindex="-1" is what lets activation
     move real focus into the landmark instead of only scrolling to it. -->

<!-- RAIL REMOVED (owner, 2026-11-21, superseding item H2 of 2026-11-16). This slot held a
     fixed 238px <aside class="sidebar"> carrying a third copy of the NAV list. The owner
     retired it: the top bar tab strip is the desktop navigation and the existing
     <details>/sec-menu drawer (<=979px) is the mobile one, so the markup below starts
     directly at <main>. The lock file was updated to match (no --rail, no .sidebar rules).
     Do not reinstate: the shell emits exactly one navigation surface per breakpoint. -->

<main id="main" tabindex="-1">
{body_open}
{BODY}
{body_close}
</main>

<footer class="site-foot">
  <div class="foot-in">
    <p class="foot-claim">Read the register, <em>not a guess.</em></p>
    <div class="foot-top">
      <div class="fcol">
        <h2>Register</h2>
        <ul>
          <li><a href="/stores">Counters</a></li>
          <li><a href="/cities">Cities</a></li>
          <li><a href="/departments">Departments</a></li>
          <!-- REMOVED FROM FOOTER 2026-11-06 (owner request): /segments, /export, /homes,
               /retail, /market, /parcels. They were linked here earlier the same day to
               surface routes with no other inbound link; the owner chose to take them out
               of the footer, so the Register column keeps only its four core entries.
               The routes still exist and still return 200 - this removes the footer links
               only, not the pages. /segments and /export therefore have no footer entry;
               /homes, /market and /parcels remain reachable via the prev/next chain from
               /retail, which is linked from the Modisoft section page. -->
        </ul>
      </div>
      <div class="fcol">
        <h2>Atlas</h2>
        <ul>
          <li><a href="/">Overview</a></li>
          <li><a href="/coverage">Coverage</a></li>
          <li><a href="/method">Method</a></li>
          <li><a href="/about">What we read</a></li>
          <li><a href="/search">Search</a></li>
        </ul>
      </div>
      <div class="fcol">
        <h2>Source</h2>
        <ul>
          <li><a href="https://www.modisoft.com" rel="noopener" target="_blank">Modisoft</a></li>
          <li><a href="/modisoft">Modisoft data</a></li>
          <li><a href="/contact">Contact</a></li>
          <li><a href="/login">Request access</a></li>
        </ul>
      </div>
    </div>
    <div class="foot-base">
      <span>&copy; {YEAR} Atlas &middot; Modisoft</span>
      <span>Anchor {ANCHOR}</span>
    </div>
    <!-- FOOTER DENOMINATORS NOTE REMOVED 2026-11-06 (owner request). It stated why the
         site quotes three fleet totals (2,090 / 2,482 / 2,494). Nothing else changed: no
         figure on any page moved, so the bases are now stated only where they were before.
         The .note class it used is still live for page bodies. -->
  </div>
  <p class="watermark" aria-hidden="true">ATLAS</p>
</footer>

<!-- Script priority (GoogleChrome/modern-web-guidance-src: optimize-script-priority).
     shell-v2.bundle.js is the one script the first paint depends on — nav, tabs, theme,
     the interactive shell. Measured 1,238 ms on the homepage, the second-longest
     resource. fetchpriority="high" lifts it during discovery.
     search-suggest.js is deliberately NOT raised: nothing visible depends on it before
     the first keystroke, so the single high slot is not diluted. The guide caps
     fetchpriority="high" at 1-2 scripts per page; this is one. Browsers without
     fetch-priority ignore the attribute. -->
<script src="/assets/shell-v2.bundle.js?v={ASSET_V}" defer fetchpriority="high"></script>
<!-- Type-ahead. Loaded separately rather than concatenated into the shell bundle: the
     bundle is hand-maintained and has no build step, so hand-editing it would be an
     untested edit to every page's JS. minisearch.js must come first — search-suggest.js
     reads window.MiniSearch and degrades to server-only when it is absent.

     minisearch.js is loaded on FIRST SEARCH INTERACTION, not on page load (2026-12-02).
     Measured on the homepage: it was the slowest resource on the page at 1,116 ms,
     still in flight after LCP. Its only consumer is search-suggest.js, which already
     guards every use with `if (... || !window.MiniSearch) return;` and answers from the
     server until the library arrives — so deferring it costs a first-keystroke delay of
     one 86 KB deferred script and nothing else. `loadMiniSearch()` is idempotent and is
     wired to focus, input and keydown on both search doors, so the library is in memory
     before the first query is issued. If the script fails, window.MiniSearch stays
     undefined and search falls back to the server exactly as it did before. -->
<script src="/assets/minisearch-loader.js?v={SG_V}" data-ms-src="/assets/minisearch.js?v={SG_V}" defer></script>
<script src="/assets/search-suggest.js?v={SG_V}" defer></script>
{SHEET}

</body>
</html>
"""
TEMPLATE = TEMPLATE.replace("{SEARCH_ICON}", SEARCH_ICON)
# Static markup, so substituted once at import rather than per request.
TEMPLATE = TEMPLATE.replace("{SHEET}", SHEET)


class _Empty(dict):
    """format_map target: an unknown placeholder renders empty instead of raising.

    A missing key used to raise KeyError inside the request handler, which meant
    the response was never written at all (observed: KeyError 'body_open').
    """

    def __missing__(self, key):
        import sys
        sys.stderr.write("shellpage_v2: missing placeholder %r\n" % key)
        return ""
