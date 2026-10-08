#!/usr/bin/env python3
"""
realtor_parse.py — Parse Realtor.com JSON-LD schema dumps into clean JSONL.

Reads raw JSON-LD output from realtor_scraper.tl (one JSON array per page)
and extracts structured property records.

Usage:
    tallow run examples/realtor_scraper.tl > realtor_raw.json
    python3 scripts/realtor_parse.py realtor_raw.json > realtor_properties.jsonl

    # Or multiple page files:
    python3 scripts/realtor_parse.py realtor_raw_pg*.json > realtor_properties.jsonl
"""

import json
import re
import sys


def extract_properties(json_ld_block: str) -> list[dict]:
    """Parse a JSON-LD block and extract all property listings."""
    try:
        data = json.loads(json_ld_block)
    except json.JSONDecodeError:
        return []

    # The JSON-LD is an array: [Place, CollectionPage]
    # CollectionPage.mainEntity.ItemList.itemListElement[]
    if not isinstance(data, list) or len(data) < 2:
        return []

    collection = data[1]
    item_list = collection.get("mainEntity", {}).get("itemListElement", [])
    
    properties = []
    for item in item_list:
        prop = {
            "address": item.get("name", ""),
            "url": "https://www.realtor.com" + item.get("url", ""),
            "image": item.get("image", ""),
            "price": int(item.get("offers", {}).get("price", 0)),
        }

        # Extract property details from mainEntity
        main = item.get("mainEntity", {})
        prop["property_type"] = main.get("@type", "").replace("SingleFamilyResidence", "House").replace("Apartment", "Condo/Apt")
        prop["bedrooms"] = main.get("numberOfBedrooms", 0)
        prop["sqft"] = main.get("floorSize", {}).get("value", 0)

        addr = main.get("address", {})
        prop["street"] = addr.get("streetAddress", "")
        prop["city"] = addr.get("addressLocality", "")
        prop["state"] = addr.get("addressRegion", "")
        prop["zip"] = addr.get("postalCode", "")

        # Open house info
        subject_of = main.get("subjectOf", [])
        if isinstance(subject_of, list):
            for event in subject_of:
                if event.get("@type") == "Event" and "Open House" in event.get("name", ""):
                    prop["open_house"] = f"{event.get('startDate', '')} - {event.get('endDate', '')}"

        properties.append(prop)

    return properties


def process_raw_output(filepath: str) -> list[dict]:
    """Process the raw Tallow output format with ---PAGE markers."""
    with open(filepath) as f:
        content = f.read()

    all_properties = []
    # Extract JSON-LD blocks between PAGE markers
    # Format: ---PAGE:N:COUNT---\n[JSON]\n---PAGE:...
    blocks = re.split(r'---PAGE:\d+:\d+---\n', content)
    
    for block in blocks:
        block = block.strip()
        if not block or block.startswith("---") or block.startswith("==="):
            continue
        # Strip trailing markers
        block = re.split(r'\n---(?:TOTAL|END)', block)[0].strip()
        if block:
            props = extract_properties(block)
            all_properties.extend(props)

    return all_properties


def process_json_files(filepath: str) -> list[dict]:
    """Process raw JSON-LD files (direct JSON array files)."""
    with open(filepath) as f:
        content = f.read()
    
    # Try as-is
    props = extract_properties(content)
    if props:
        return props
    
    # Try splitting by PAGE markers
    return process_raw_output(filepath)


def main():
    if len(sys.argv) < 2:
        print("Usage: python3 scripts/realtor_parse.py <json_files...>", file=sys.stderr)
        sys.exit(1)

    all_properties = []
    for filepath in sys.argv[1:]:
        try:
            props = process_json_files(filepath)
            all_properties.extend(props)
            # Try raw output format if no properties found
            if not props:
                props = process_raw_output(filepath)
                all_properties.extend(props)
            print(f"[{filepath}] {len(props)} properties", file=sys.stderr)
        except Exception as e:
            print(f"[{filepath}] ERROR: {e}", file=sys.stderr)

    for prop in all_properties:
        print(json.dumps(prop))

    print(f"\nTotal: {len(all_properties)} properties", file=sys.stderr)


if __name__ == "__main__":
    main()
