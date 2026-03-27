#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Tallow Chat Redesign — Claude Code Frontend Skills Installer
# ============================================================================
# Installs all recommended skills for the chat UI redesign.
# Run from your Tallow project root directory.
#
# Usage:
#   chmod +x install-frontend-skills.sh
#   ./install-frontend-skills.sh          # Install to current project
#   ./install-frontend-skills.sh --global  # Install globally (~/.claude/skills)
# ============================================================================

SCOPE=""
SKILLS_FLAGS="-a claude-code -y"  # non-interactive, claude-code agent

if [[ "${1:-}" == "--global" ]]; then
  SCOPE="-g"
  echo "📦 Installing skills GLOBALLY (~/.claude/skills)"
else
  echo "📦 Installing skills to PROJECT (.claude/skills)"
fi

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " TIER 1 — Core Design Skills"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""

# 1. Anthropic Official Frontend Design (65K+ stars, 277K+ installs)
echo "🎨 [1/9] Anthropic frontend-design (official)"
npx skills add anthropics/claude-code \
  --skill frontend-design \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed — try manual: /plugin marketplace add anthropics/claude-code"

# 2. Taste Skill (4.3K stars) — tunable design variance/motion/density
echo ""
echo "🎛  [2/9] Leonxlnx/taste-skill (high-agency frontend)"
npx skills add Leonxlnx/taste-skill \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed — try manual: git clone https://github.com/Leonxlnx/taste-skill"

# 3. UI/UX Pro Max (29K+ stars) — design database with 97 palettes, 57 font pairings
echo ""
echo "🧠 [3/9] nextlevelbuilder/ui-ux-pro-max-skill"
npx skills add nextlevelbuilder/ui-ux-pro-max-skill \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed — check https://github.com/nextlevelbuilder/ui-ux-pro-max-skill"

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " TIER 2 — Quality & Architecture"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""

# 4. Vercel Web Design Guidelines (22K stars, 133K+ installs)
echo "✅ [4/9] Vercel web-design-guidelines"
npx skills add vercel-labs/agent-skills \
  --skill web-design-guidelines \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed"

# 5. Vercel React Composition Patterns (19K+ stars)
echo ""
echo "🧩 [5/9] Vercel composition-patterns (React best practices)"
npx skills add vercel-labs/agent-skills \
  --skill composition-patterns \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed"

# 6. UI Skills Pack — baseline, accessibility, motion/perf
echo ""
echo "🔧 [6/9] UI Skills pack (baseline + a11y + motion)"
npx ui-skills add baseline-ui 2>/dev/null || true
npx ui-skills add fixing-accessibility 2>/dev/null || true
npx ui-skills add fixing-motion-performance 2>/dev/null || true
echo "  ℹ  If ui-skills not found: npm i -g ui-skills"

# 7. Google Labs shadcn-ui skill
echo ""
echo "🖼  [7/9] Google Labs shadcn-ui"
npx skills add google-labs-code/stitch-skills \
  --skill shadcn-ui \
  $SKILLS_FLAGS $SCOPE || echo "  ⚠ Failed — check https://github.com/google-labs-code"

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " TIER 3 — Workflow & Dev Lifecycle"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""

# 8. Obra Superpowers (40K+ stars)
echo "⚡ [8/9] Obra superpowers (multi-agent workflow)"
npx skills add obra/superpowers \
  $SKILLS_FLAGS $SCOPE || {
  echo "  ⚠ Trying plugin marketplace instead..."
  echo "  Run in Claude Code: /plugin marketplace add obra/superpowers-marketplace"
}

# 9. VoltAgent Awesome Skills — Web Wizard bundle
echo ""
echo "📚 [9/9] VoltAgent awesome-agent-skills (mega collection)"
echo "  ℹ  Full collection (1,234+ skills). Install selectively or use the bundle:"
echo ""
echo "  # Option A: Full bundle (all 1,234+ skills)"
echo "  npx antigravity-awesome-skills --claude"
echo ""
echo "  # Option B: Cherry-pick frontend skills only"
echo "  npx skills add VoltAgent/awesome-agent-skills --list  # see what's available"
echo ""
echo "  Skipping auto-install (too large). Run one of the above manually."

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " POST-INSTALL"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""

# Verify
echo "📋 Installed skills:"
npx skills list 2>/dev/null || npx skills ls -a claude-code 2>/dev/null || echo "  Run 'npx skills list' to verify"

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " QUICK REFERENCE — Using the skills"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""
echo "  Skills auto-activate based on context, but you can also invoke directly:"
echo ""
echo "    /frontend-design Build a dark, editorial chat interface for an"
echo "                     encrypted messaging app. Glass morphism, PP Eiko"
echo "                     headings, violet-500 accents, oklch color system."
echo ""
echo "    /baseline-ui @src/components/ChatBubble.tsx"
echo "    /fixing-accessibility @src/components/ChatBubble.tsx"
echo "    /fixing-motion-performance @src/components/ChatBubble.tsx"
echo ""
echo "  Recommended chain: Design → Craft → A11y → Perf"
echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo " OPTIONAL — Taste Skill Tuning"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""
echo "  Edit the taste-skill SKILL.md and set these values for a chat UI:"
echo ""
echo "    DESIGN_VARIANCE: 7    # bold but not chaotic"
echo "    MOTION_INTENSITY: 6   # smooth transitions, not overwhelming"
echo "    VISUAL_DENSITY: 8     # chat UIs need density"
echo ""
echo "  File location:"
echo "    Project: .claude/skills/taste-skill/SKILL.md"
echo "    Global:  ~/.claude/skills/taste-skill/SKILL.md"
echo ""
echo "✅ Done! Restart your Claude Code session to pick up all skills."
