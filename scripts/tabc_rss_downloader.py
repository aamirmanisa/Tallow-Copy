#!/usr/bin/env python3
"""
TABC License Roster Downloader — Revenue Stream Solutions location extraction
Uses direct HTTP POST to navigate the ASP.NET WebForms postback chain,
downloads county-level CSV rosters, and filters for Songwriters Texas patterns.

The TABC "Create a list of Licenses" (Roster) has NO CAPTCHA.
Flow: Agreement → Welcome → Roster → Add Location → Select County → Submit → Summary → Download CSV
"""
import re, urllib.parse, os, sys, csv, io, time
import requests

OUT = "/mnt/Personal/Nixe/artifacts/rss_research/tabc_rosters"
COUNTIES = ["TRAVIS", "WILLIAMSON", "BASTROP", "BELL", "NUECES", "LEE", "CALDWELL", "HAYS"]
BASE = "https://apps.tabc.texas.gov/publicinquiry"

os.makedirs(OUT, exist_ok=True)

session = requests.Session()
session.headers.update({
    "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
    "Referer": "https://www.tabc.texas.gov/public-information/tabc-public-inquiry/",
})

def extract_viewstate(html):
    vs = re.search(r'id="__VIEWSTATE"\s+value="([^"]+)"', html)
    vg = re.search(r'id="__VIEWSTATEGENERATOR"\s+value="([^"]+)"', html)
    ev = re.search(r'id="__EVENTVALIDATION"\s+value="([^"]+)"', html)
    return vs.group(1) if vs else None, vg.group(1) if vg else None, ev.group(1) if ev else None

def post_form(url, data_dict, referer=None):
    headers = {}
    if referer:
        headers["Referer"] = referer
    return session.post(url, data=data_dict, headers=headers)

print("=== TABC ROSTER CSV DOWNLOADER ===")
print()

all_locations = []

for idx, county in enumerate(COUNTIES):
    print(f"[{idx+1}/{len(COUNTIES)}] {county} County")
    
    # Step 1: Navigate to agreement page then roster
    # The agreement page stores the session
    r = session.get(f"{BASE}/Roster.aspx")
    html = r.text
    vs, vg, ev = extract_viewstate(html)
    
    if 'TABCRegulatoryAgreement' in html or 'Acknowledge' in html:
        print("  → At agreement page, acknowledging...")
        # Acknowledge the agreement
        data = {
            '__VIEWSTATE': vs,
            '__VIEWSTATEGENERATOR': vg,
            '__EVENTVALIDATION': ev,
            'ctl00$MainContent$btnAcknowledge': 'Acknowledge and Proceed'
        }
        r = post_form(f"{BASE}/Roster.aspx", data, referer=f"{BASE}/Roster.aspx")
        html = r.text
        vs, vg, ev = extract_viewstate(html)
    
    if 'Public Inquiry System' in html or 'License(s) Status' in html:
        print("  → At welcome/roster page")
    else:
        print(f"  → UNEXPECTED page, saving...")
        with open(f"{OUT}/{county}_debug_initial.html", 'w') as f:
            f.write(html)
    
    # Step 2: If at welcome page, click "Create a list of Licenses: Old Layout"
    # The welcome and roster are on the same page with different panels
    if 'Create a list of Licenses' in html and 'Old Layout' in html:
        # Find the Old Layout link - it's likely an asp:LinkButton
        # Try posting with the Old Layout event target
        old_layout_match = re.search(r'id="([^"]*Old[^"]*Layout[^"]*)"', html) or \
                          re.search(r'href="[^"]*Old[^"]*Layout[^"]*"', html)
        
        # Try clicking Old Layout by posting with the right target
        link_ids = re.findall(r'id="(ctl00\$MainContent\$[^"]*[Oo]ld[^"]*)"', html)
        if link_ids:
            target = link_ids[0].replace('$', ':')
            data = {
                '__VIEWSTATE': vs,
                '__VIEWSTATEGENERATOR': vg,
                '__EVENTVALIDATION': ev,
                '__EVENTTARGET': target,
            }
            r = post_form(f"{BASE}/Roster.aspx", data, referer=f"{BASE}/Roster.aspx")
            html = r.text
            vs, vg, ev = extract_viewstate(html)
            print("  → Clicked Old Layout")
    
    # Now we should be at the Roster form with Add/Edit buttons
    if 'Add/Edit' not in html and 'btnLocation' not in html:
        print("  → Roster form not found, trying welcome page links...")
        # Save for debugging
        with open(f"{OUT}/{county}_debug_roster.html", 'w') as f:
            f.write(html)
        # Try going through welcome page
        r = session.get(f"{BASE}/Roster.aspx")
        html = r.text
        vs, vg, ev = extract_viewstate(html)
    
    # Step 3: Click Add/Edit for Location
    data = {
        '__VIEWSTATE': vs,
        '__VIEWSTATEGENERATOR': vg,
        '__EVENTVALIDATION': ev,
        'ctl00$MainContent$btnLocation': 'Add/Edit'
    }
    r = post_form(f"{BASE}/Roster.aspx", data, referer=f"{BASE}/Roster.aspx")
    html = r.text
    vs, vg, ev = extract_viewstate(html)
    print("  → Location form open")
    
    # Step 4: Select county and Submit Entry
    county_dropdown = re.search(r'<select[^>]*name="([^"]*ddlCounty[^"]*)"', html)
    if county_dropdown:
        ddl_name = county_dropdown.group(1)
        data = {
            '__VIEWSTATE': vs,
            '__VIEWSTATEGENERATOR': vg,
            '__EVENTVALIDATION': ev,
            ddl_name: county,
            'ctl00$MainContent$btnSubmit': 'Submit Entry'
        }
        r = post_form(f"{BASE}/Roster.aspx", data, referer=f"{BASE}/Roster.aspx")
        html = r.text
        vs, vg, ev = extract_viewstate(html)
        print(f"  → Selected {county}")
    else:
        print("  → County dropdown not found!")
        with open(f"{OUT}/{county}_debug_location.html", 'w') as f:
            f.write(html)
        continue
    
    # Step 5: Go To Summary Page
    summary_btn = re.search(r'name="([^"]*btnSubmit[^"]*)"[^>]*value="Go To Summary Page"', html)
    if not summary_btn:
        summary_btn = re.search(r'name="([^"]*Summary[^"]*)"', html)
    
    if summary_btn:
        btn_name = summary_btn.group(1)
        data = {
            '__VIEWSTATE': vs,
            '__VIEWSTATEGENERATOR': vg,
            '__EVENTVALIDATION': ev,
            btn_name: 'Go To Summary Page'
        }
        r = post_form(f"{BASE}/Roster.aspx", data, referer=f"{BASE}/Roster.aspx")
        html = r.text
        print(f"  → At summary page ({len(html)} bytes)")
        
        # Save the summary HTML
        with open(f"{OUT}/{county}_summary.html", 'w') as f:
            f.write(html)
        
        # Step 6: Extract data from summary page
        # The summary page typically shows a table with license data
        # Parse HTML table rows
        rows = re.findall(r'<tr[^>]*>(.*?)</tr>', html, re.DOTALL)
        cells_in_rows = []
        for row in rows:
            cells = re.findall(r'<td[^>]*>(.*?)</td>', row, re.DOTALL)
            cells_in_rows.append([re.sub(r'<[^>]+>', '', c).strip() for c in cells])
        
        if cells_in_rows:
            print(f"  → Found {len(cells_in_rows)} data rows")
            with open(f"{OUT}/{county}_data.txt", 'w') as f:
                for row in cells_in_rows:
                    f.write('\t'.join(row) + '\n')
        
        # Also try to find CSV/Excel download link
        csv_links = re.findall(r'href="([^"]*\.(?:csv|xls|xlsx)[^"]*)"', html)
        export_links = re.findall(r'href="([^"]*[Ee]xport[^"]*|[^"]*[Dd]ownload[^"]*|[^"]*[Cc][Ss][Vv][^"]*)"', html)
        
        if csv_links:
            print(f"  → Found CSV link: {csv_links[0]}")
            csv_url = csv_links[0]
            if not csv_url.startswith('http'):
                csv_url = f"{BASE}/{csv_url.lstrip('/')}"
            r_csv = session.get(csv_url)
            if r_csv.status_code == 200:
                csv_path = f"{OUT}/{county}_roster.csv"
                with open(csv_path, 'wb') as f:
                    f.write(r_csv.content)
                print(f"  → Downloaded CSV: {csv_path} ({len(r_csv.content)} bytes)")
                
                # Parse CSV for RSS patterns
                try:
                    reader = csv.reader(io.StringIO(r_csv.content.decode('utf-8', errors='replace')))
                    for row in reader:
                        row_str = '|'.join(row).upper()
                        if any(term in row_str for term in ['SONGWRITER', 'REVENUE STREAM', '15527 DEBBA', '2028 E BEN WHITE']):
                            print(f"  ★ RSS MATCH: {' | '.join(row)}")
                            all_locations.append(row)
                except Exception as e:
                    print(f"  CSV parse error: {e}")
        else:
            print(f"  → No CSV link found. Export links: {export_links[:3]}")
    else:
        print("  → Summary button not found")
        with open(f"{OUT}/{county}_debug_nosummary.html", 'w') as f:
            f.write(html)
    
    print()

# Write all RSS locations found
if all_locations:
    rss_csv = f"{OUT}/../rss_locations_discovered.csv"
    with open(rss_csv, 'w', newline='') as f:
        writer = csv.writer(f)
        writer.writerow(['Trade Name', 'Owner', 'Address', 'City', 'County', 'License Type', 'Status'])
        for loc in all_locations:
            writer.writerow(loc)
    print(f"\n=== RSS LOCATIONS: {len(all_locations)} found ===")
    print(f"Saved to: {rss_csv}")
else:
    print("\n=== NO RSS MATCHES FOUND ===")
    print("Check summary HTML files in " + OUT + " for manual review")
