#!/usr/bin/env python3
"""Atlas — Modisoft department taxonomy.

The register stores whatever each operator typed into their till, so the same trade
appears under many names: CIGARETTE / CIGARETTES / CIG CARTON / CIGAR / CIGS,
ICECREAM / ICE CREAM, and so on. Statewide totals that add raw names together
double-count. This module maps raw department names to canonical families so that
cross-store comparison is valid.

Mapping is by ordered regex rules; first match wins. Every rule is explicit so a
reader can audit why a name landed in a family. Names that match nothing fall into
"Other" and are reported, never silently dropped.

Usage:
    python3 dept_taxonomy.py            # report coverage over data/snapshot.json
    python3 dept_taxonomy.py --json     # machine-readable family counts
"""
from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys

SNAPSHOT = pathlib.Path(__file__).resolve().parents[1] / "data" / "snapshot.json"

# (family, pattern) — order matters, first match wins.
# Keep the specific before the general: CIGARILLOS before CIGAR, ICE BAG before ICE.
RULES: list[tuple[str, str]] = [
    # --- tobacco -----------------------------------------------------------
    ("Tobacco · cigarettes", r"\bcigs?\b|\bcigare?ttes?\b|\bcigratte?s?\b|\bcig\s*cart?on\b|\bcigarette carton\b|\bcartons?\b|\bpacks?\b|\bcig\b"),
    ("Tobacco · cigars", r"\bcigar(illos?|s)?\b|\bcigarillo|\bswisher|\bblack ?mild|\bwhite owl\b|\bphillies\b"),
    ("Tobacco · smokeless", r"\bsnuff\b|\bchew(ing)?\b|\bdip(ping)?\b|\bgrizzly\b|\bcope\b|\bmoist snuff\b"),
    ("Tobacco · vape & other", r"\be-?cig|\bvap(e|or|es|ing)\b|\bnicotine\b|\bpuff|\bjuul\b|\bpods?\b|\bdisposable vape\b|\blighter|\bashtray|\bsmoking\b"),
    ("Tobacco · general", r"\btobacco\b|\btobbacco\b|\btobac?co\b"),

    # --- alcohol -----------------------------------------------------------
    ("Alcohol · beer", r"\bbeers?\b|\bsingle beer\b|\b12 ?pack\b|\b6 ?pack\b|\bmalt\b|\bbud\b|\bcoors\b|\bmiller\b|\bcorona\b|\bmichelob\b|\bmodelo\b"),
    ("Alcohol · wine", r"\bwines?\b|\bchampagne\b|\bros[eé]\b|\bmerlot\b|\bchardonnay\b|\bcabernet\b"),
    ("Alcohol · liquor", r"\bliquors?\b|\bspirits?\b|\bwhisk(e)?y\b|\bvodka\b|\btequila\b|\brum\b|\bgin\b|\bbourbon\b|\bscotch\b|\bmezcal\b"),
    ("Alcohol · general", r"\balcohol\b|\bbooze\b"),

    # --- lottery -----------------------------------------------------------
    ("Lottery", r"\blottery\b|\blotto\b|\bscratch\b|\binstant ticket|\bgame ticket\b|\bon ?line lotto\b|\b6/49\b|\bmega\b|\bpowerball\b"),

    # --- drinks ------------------------------------------------------------
    ("Drinks · fountain", r"\bfountain\b|\bsoda fountain\b|\bfreeze\b|\bfrozen\b|\bblend\b|\bslush|\bicee\b|\bicce\b"),
    ("Drinks · energy", r"\benergy\b|\benergy drink|\bred bull\b|\bmonster\b|\brockstar\b|\bbang\b|\bcelsius\b"),
    ("Drinks · water & ice", r"\bwater\b|\bice bag\b|\bbagged ice\b|\bice(?!\s*cream)\b|\bpropane\b|\bfire ?wood\b|\bcharcoal\b"),
    ("Drinks · soda & juice", r"\bsoda\b|\bpop\b|\bjuice\b|\bcokes?\b|\bcola\b|\bpepsi\b|\bsprite\b|\bdr pepper\b|\bsoft drink"),
    ("Drinks · coffee", r"\bcoffee\b|\bcapp?uchino\b|\bcapachino\b|\bespresso\b|\blatte\b|\bcappuccino\b|\bfrappe"),
    ("Drinks · general", r"\bdrinks?\b|\bbeverages?\b"),

    # --- food --------------------------------------------------------------
    ("Food · prepared", r"\bdel[iy]\b|\bpizza\b|\bhot food\b|\bfood ?service\b|\bfried\b|\broller\b|\btaqueria\b|\btacos?\b|\bburrito|\bsandwich|\bcheeseburger\b|\bchicken\b|\bwings?\b|\bsoup\b"),
    ("Food · bakery", r"\bbakery\b|\bdoughnut|\bdonut|\bpastry\b|\bmuffin\b"),
    ("Food · snacks", r"\bsnacks?\b|\bchips?\b|\bfrito|\bdorito|\bpretzel\b|\bcookie\b|\bcracker\b|\bnuts?\b|\bjerky\b|\bbeef stick\b"),
    ("Food · candy & gum", r"\bcandy\b|\bgum\b|\bchocolate\b|\btaffy\b|\bcaramels?\b"),
    ("Food · ice cream", r"\bice ?cream\b|\bicecream\b|\bgelato\b|\bpopsicle\b|\bnovelt"),
    ("Food · grocery & dairy", r"\bgrocery\b|\bdairy\b|\bmilk\b|\bbread\b|\bcereal\b|\bcanned\b|\bmeat\b|\bproduce\b|\bflour\b|\bsugar\b|\beggs?\b|\bbutter\b|\bcheese\b"),

    # --- non-consumable retail --------------------------------------------
    ("Automotive", r"\bauto(motive)?\b|\boil\b|\bmotor oil\b|\bcar ?wash\b|\btires?\b|\bfluids?\b|\bwindshield\b|\bwasher\b"),
    ("Health & beauty", r"\bhba\b|\bhealth\b|\bbeauty\b|\bmedicines?\b|\bpharm|\bpersonal care\b|\bshampoo\b|\bcough\b|\bpain\b|\bfirst aid\b|\bcondoms?\b"),
    ("Household & hardware", r"\blaundry\b|\bdetergent\b|\bcleaning\b|\bpaper towel|\btoilet\b|\bhardware\b|\btools?\b|\bbatter(y|ies)\b|\bbulbs?\b|\bcharcoal\b|\bgrill\b|\bboot\b|\bbelt\b|\bsombrero\b|\bapparel\b|\bclothing\b|\bshirts?\b|\bcaps?\b|\bhats?\b|\banglers?\b|\bfishing\b|\bhunting\b"),
    ("Novelty & general", r"\bnovelt|\bgeneral\b|\bgen\.?\s*merd|\bgift\b|\btoy\b|\bsouvenir\b|\bcard(?!board)\b|\bmisc\b|\bsundry\b|\bother\b|\bmiscella"),

    # --- tax buckets -------------------------------------------------------
    ("Tax & tender buckets", r"\btax(able)?\b|\bnon ?tax|\bnon-tax|\bexempt\b|\bvalero\b|\bgift card\b|\bprepaid\b|\bbottle deposit\b|\bcredit\b|\bdeb[iy]t\b|\bcash\b|\bebt\b|\bw\.?i\.?c\b"),
]

COMPILED = [(fam, re.compile(pat, re.IGNORECASE)) for fam, pat in RULES]


# --- suffix-tolerant fallback -------------------------------------------------
# Operator typos routinely drop or bend the plural (SANDWHICHES, GUMS, COFFE,
# GROCER). Rather than let one missing "s" send a name to "Other", retry the
# matched rules against a normalised form: lowercase, punctuation stripped, and
# common plural/typo endings folded to a single stem.
_SUFFIX_RULES: list[tuple[str, str]] = [
    ("Tobacco · cigarettes", r"cig(arette|erette|garette|arette)?s?$|^cigs?$|cigr?at+es?$|cigart?e?s?$|^cigaretts$|^cigrattes$"),
    ("Tobacco · cigars", r"^cigars?$|cigarill?s?$|swisher|black ?mild|white ?owl|phillies"),
    ("Tobacco · smokeless", r"snuff|chew|dipging|grizzly|cope$"),
    ("Tobacco · vape & other", r"va?pe|vapor|juul|puff|nicotine|ashtray|lighter|smokeshop|cbd|eliquid|ecig|hookah|rolling ?papers?$"),
    ("Tobacco · general", r"toba?cco|tobacco|tabacco|tobbaco|marlboro|camel|newport|pallmall"),
    ("Alcohol · beer", r"beers?$|singlebeer|malt|hard ?seltzer"),
    ("Alcohol · wine", r"wines?$|champagne|prosecco|^brandy$|cognac"),
    ("Alcohol · liquor", r"liquor|liqueur|spirits$|whisk|vodka|tequila|premix|mixers?$|daiquiri|rtd$"),
    ("Alcohol · general", r"^alcohol$|booze"),
    ("Lottery", r"lottery|lotto|scratch|powerball|megamillions"),
    ("Drinks · fountain", r"fountain|slush|icee|frozen|freeze|smooth?y|colddispensed"),
    ("Drinks · energy", r"energy|redbull|monster|celsius|isotonic|^gatorade$|powerade|^hydroxie$"),
    ("Drinks · water & ice", r"^water$|^ice$|icebag|propane|firewood|aluminium|aluminum|bluerhino"),
    ("Drinks · soda & juice", r"sodas?$|^pop$|juice|coke|cola|pepsi|sprite|softdrink|colddispbev|dispbev|noncarbonated|packagedbev"),
    ("Drinks · coffee", r"coff?ee?$|coffe|capp?ucc?h?ino|espresso|latte|frappe|^tea$|bottledtea|hotdispbev|hotdispensed"),
    ("Drinks · general", r"drinks?$|^bev$|beverage|dispensedbev|refreshment"),
    ("Food · prepared", r"deli|pizza|hotfood|fried|taqueria|taco|burrito|sandwich|salmich|sandwhich|burger|chicken|bonapetite|fastfood|krispykrunchy|breakfast|brakfast"),
    ("Food · bakery", r"bakery|donut|doughnut|pastry|muffin|hostess|twinkie|cupcake|cakes?$"),
    ("Food · snacks", r"snacks?$|chips?$|frito|dorito|pretzel|cookie|cracker|nuts?$|candybars?$|grabngo|grabfood|^food$|jacklink|bluesnk|snowcone|bigred|proteinbar|freal"),
    ("Food · candy & gum", r"candy|cand(y|i|ie)s?$|gums?$|gumm(y|ies)$|chocolate|mints?$|^bigred$"),
    ("Food · ice cream", r"icecream|^icream$|ice$cream|gelato|popsicle|yogurt|snowcone"),
    ("Food · grocery & dairy", r"grocer|grocery|dairy|milk|bread|flour|sugar|nonfoods?$|cannedgoods?|nongrocer|nonediblegro|perishablegro|^ntgroc$|dogfood|catfood|petfood|animalfood|dressing|pickel|pickle|fruitcups?|^fruit$"),
    ("Automotive", r"auto|motor ?oil|truck ?suppl|carwash|tires?$|wipers?$"),
    ("Health & beauty", r"hba|haba|hbc|hbw|health|beauty|medicine|pharm|pet ?care|lovepills?$|condom|kratom|hemp|pills$|alternativesn|^genmerch$|otp|perfume|cologne|lynco|detox"),
    ("Household & hardware", r"laundry|detergent|cleaning|paper ?towel|store ?suppl|store ?use|hardware|tools?$|callin ?g?cards?$|keychain|household|accessor|disposable|storeservic|money ?order|house ?use|kitchen|supplies$|merchandise$|stationary|^glass$|copyfax|storecoupon|charger|uhaul"),
    ("Novelty & general", r"novelt|nove?lty|novality|general|sundry|gift|cards?$|others?$|exoticgoods|uncategori|^toys?$|publication|newspaper|^plunotfound$|^mods$|^delta$|bigg? ?madre|^baits?$|^store$|^daily$|^testcdept$|^testadept$|^testbdept$|^dept13$|phillipmorris|^tobtubes$|flower|andrew|donation"),
    ("Tax & tender buckets", r"tax|exempt|taxebal|taxab|txw ?sales"),
]
_SUFFIX = [(fam, re.compile(pat)) for fam, pat in _SUFFIX_RULES]


def classify(name: str) -> str:
    """Return the canonical family for one raw department name.

    Two passes: the precise rules first, then a suffix-tolerant fallback that
    survives the operator spellings the register is full of. Anything that
    still misses returns "Other" and is reported, never silently dropped.
    """
    if not name:
        return "Unlabelled"
    n = re.sub(r"\s+", " ", str(name)).strip()
    for fam, rx in COMPILED:
        if rx.search(n):
            return fam
    flat = re.sub(r"[^a-z]", "", n.lower())
    for fam, rx in _SUFFIX:
        if rx.search(flat):
            return fam
    return "Other"


def load_names(path: pathlib.Path) -> tuple[list[str], list[int]]:
    d = json.load(open(path))
    m = d["meta"]
    return m["dept_names"], m["dept_counts"]


def report(path: pathlib.Path) -> int:
    names, counts = load_names(path)
    fam_names: dict[str, list[str]] = {}
    fam_stores: dict[str, int] = {}
    fam_raw: dict[str, int] = {}

    for n, c in zip(names, counts):
        f = classify(n)
        fam_names.setdefault(f, []).append(n)
        fam_stores[f] = fam_stores.get(f, 0) + int(c or 0)
        fam_raw[f] = fam_raw.get(f, 0) + 1

    order = sorted(fam_stores, key=lambda f: -fam_stores[f])
    print(f"raw department names : {len(names):,}")
    print(f"canonical families   : {len(order)}\n")
    print(f"{'family':32} {'raw names':>10} {'store-slots':>12}")
    print("-" * 58)
    for f in order:
        print(f"{f:32} {fam_raw[f]:>10} {fam_stores[f]:>12,}")

    other = fam_names.get("Other", [])
    covered = len(names) - len(other)
    print(f"\nclassified {covered:,} of {len(names):,} raw names "
          f"({covered / len(names) * 100:.1f}%)")
    print(f"unmatched ('Other')  : {len(other):,}")
    if other:
        print("sample unmatched     :", ", ".join(other[:15]))
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--snapshot", type=pathlib.Path, default=SNAPSHOT)
    a = ap.parse_args()
    if not a.snapshot.exists():
        print(f"snapshot not found: {a.snapshot}", file=sys.stderr)
        return 2
    if a.json:
        names, counts = load_names(a.snapshot)
        agg: dict[str, int] = {}
        for n, c in zip(names, counts):
            f = classify(n)
            agg[f] = agg.get(f, 0) + int(c or 0)
        print(json.dumps(agg, indent=2, sort_keys=True))
        return 0
    return report(a.snapshot)


if __name__ == "__main__":
    raise SystemExit(main())
