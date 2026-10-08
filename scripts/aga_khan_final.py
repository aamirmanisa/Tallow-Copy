#!/usr/bin/env python3
"""Final update: Agent 4 property/asset findings plus corrections"""
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side

path = "/mnt/Personal/Nixe/artifacts/aga_khan_dossier.xlsx"
wb = openpyxl.load_workbook(path)

dfont = Font(name='Arial', size=10)
hfont = Font(name='Arial', bold=True, size=11, color='FFFFFF')
hfill = PatternFill(start_color='1F4E79', end_color='1F4E79', fill_type='solid')
yfill = PatternFill(start_color='FFFFCC', end_color='FFFFCC', fill_type='solid')
tborder = Border(left=Side('thin'), right=Side('thin'), top=Side('thin'), bottom=Side('thin'))
walign = Alignment(wrap_text=True, vertical='top')

def dat(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font = dfont; cl.alignment = walign; cl.border = tborder

# ═══ PROPERTIES corrections ═══
ws = wb["PROPERTIES"]
# Fix Aiglemont address and add phone
for r in range(3, ws.max_row+1):
    v = ws.cell(row=r, column=2).value
    if v and "Aiglemont Estate" in str(v):
        ws.cell(row=r, column=3).value = "4 Avenue François Mathet, 60270 Gouvieux"  # corrected address
        ws.cell(row=r, column=5).value = "49.1787, 2.4283"  # corrected coords
        ws.cell(row=r, column=10).value = "CORRECTED: 122 hectares, 108 horse boxes, 6 barns. Phone: +33 3 44 58 60 00"
        for c in range(1,11): ws.cell(row=r, column=c).fill = yfill

# Fix AKDN HQ address
for r in range(3, ws.max_row+1):
    v = ws.cell(row=r, column=2).value
    if v and "Aga Khan Foundation – Geneva" in str(v):
        ws.cell(row=r, column=3).value = "Avenue de la Paix 1, 1202 Genève"
        ws.cell(row=r, column=6).value = "46.2239, 6.1483"

# Bell Island details
for r in range(3, ws.max_row+1):
    v = ws.cell(row=r, column=2).value
    if v and "Bell Island" in str(v):
        ws.cell(row=r, column=4).value = "349 acres | Purchased 2009 | $100M"
        ws.cell(row=r, column=6).value = "24.3061, -76.5578"
        ws.cell(row=r, column=10).value = "UPDATED: 349 acres, heliport, 2 large homes, 3 guest cottages ($8M renovation), employee housing. Purchased via offshore company. Trudeau visits (2014-2017) caused ethics violation"

# Henrique de Mendonça Palace
for r in range(3, ws.max_row+1):
    v = ws.cell(row=r, column=2).value
    if v and "Henrique de Mendonça" in str(v):
        ws.cell(row=r, column=3).value = "Rua Marquês de Fronteira, Lisbon"
        ws.cell(row=r, column=10).value = "Seat of Ismaili Imamat since 2018. Where Aga Khan IV died Feb 4, 2025"

# Add new properties
PH = ["Property Name","Type","Full Address","City/Region","Country","Coordinates","Est. Value","Status","Source","Notes"]
new_props = [
    ["Aiglemont Training Center","Equestrian Center","4 Av. François Mathet, 60270 Gouvieux","Gouvieux","France","49.1787, 2.4283","Part of Aiglemont","Operational","Agent research","108 horse boxes, 6 barns, Les Aigles gallops, 100-box capacity. Adjacent to primary residence"],
    ["Ver.soix Villa (AK III)","Historic Villa","Ver.soix","Geneva","Switzerland","","","Historical","Agent research","Aga Khan III died here 1957; Geneva lakeside property"],
    ["Paris Residence","Private Residence","Paris","Paris","France","","","Private","Agent research","Wedding ceremonies held here 1969"],
    ["Château de Chantilly (Restoration)","Historic Restoration","Chantilly, Oise","Chantilly","France","","","Completed","Agent research","AK IV contributed to restoration of historic château near Aiglemont"],
    ["CIGA Hotels (former)","Hotel Chain","Venice & other Italian cities","Multiple","Italy","","~$400/night","Formerly owned by AK IV","Agent research","Luxury Italian hotel chain; owned in 1990s"],
    ["Ballymacoll Stud","Stud Farm","County Meath","County Meath","Ireland","","","Operational","Agent research","Acquired 1970s"],
    ["Haras de Val-Henry","Stud Farm","Livarot, Calvados","Normandy","France","","","Operational","Agent research","Acquired March 2005"],
]
row_start = ws.max_row + 1
for i, row in enumerate(new_props):
    ws.append(row); dat(ws, row_start+i, len(PH))

# ═══ ASSETS corrections ═══
ws = wb["ASSETS"]
# Alamshar SOLD
for r in range(3, ws.max_row+1):
    v = ws.cell(row=r, column=2).value
    if v and "Alamshar" in str(v) and "YACHT" in str(ws.cell(row=r, column=1).value or ""):
        ws.cell(row=r, column=3).value = "Devonport Yachts 50m/165ft, 6 gas turbines, Pininfarina design"
        ws.cell(row=r, column=4).value = "£100–200M (sold)"
        ws.cell(row=r, column=8).value = "**SOLD December 2025**"
        for c in range(1,9): ws.cell(row=r, column=c).fill = yfill

# New yachts
AH = ["Asset Category","Asset Name/Description","Make/Model","Value (Est.)","Year Acquired","Registration/Location","Current Status","Source"]
new_assets = [
    ["YACHT","Zarkava (motor yacht)","~26.5m motor yacht","$5–10M","~2010","Mediterranean","Active","Agent research","Named after champion filly Zarkava (Arc winner 2008)"],
    ["YACHT","Valyra (motor yacht)","Hodgdon ~26.5m motor yacht","$5–10M","~2012","Mediterranean","Active","Agent research","Named after Prix de Diane winner Valyra (2012)"],
    ["YACHT","Shergar (high-speed motor yacht)","Twin Allison 6,100 hp gas turbines, 45kt","$5–10M","","","Active","Agent research","Named after champion Shergar; high-speed vessel"],
    ["AIRCRAFT","Second transcontinental jet","Business jet (type unconfirmed)","$30–50M","","","Active","NBC 2005","Reportedly owned second jet; photographed Entebbe Uganda 2006"],
    ["HORSES","Champion: Harzand","Epsom Derby + Irish Derby 2016","Priceless","2016","Ireland","At stud","Agent research","Trained by Dermot Weld; dual Derby winner"],
    ["HORSES","Champion: Daylami","Multiple G1 winner","Priceless","","","","Agent research","Champion older horse"],
    ["ART","Aga Khan Museum Collection","~1,200 objects spanning 9th–21st centuries","$500M–1B+","Lifetime","77 Wynford Dr, Toronto","Museum collection","Agent research","Islamic art: manuscripts, ceramics, metalwork, textiles"],
    ["ART","Marcel Boussac Bloodstock","Historic French breeding stock","£4,700,000","1978","France","Integrated into studs","Agent research","Acquired entire Boussac bloodstock; foundation of French operation"],
    ["ART","Anna Dupré Bloodstock","Historic bloodstock","£1,300,000","1977","","Integrated","Agent research","Key acquisition for breeding program"],
]
row_start = ws.max_row + 1
for i, row in enumerate(new_assets):
    ws.append(row); dat(ws, row_start+i, len(AH))

# ═══ RACING corrections ═══
ws = wb["RACING"]
new_horses = [
    ["Champion: Harzand","Racehorse/Breeder","Ireland","","Epsom Derby + Irish Derby 2016","Priceless","Agent research"],
    ["Champion: Daylami","Racehorse/Breeder","","","Multiple G1 winner, Champion older horse","Priceless","Agent research"],
    ["Champion Sires","Breeding","Multiple","","Rahy, Machiavellian, Siyouni, Zarak — foundation sires","$50M+ combined","Agent research"],
    ["Aga Khan Studs — Statistics","Performance","France","","Leading breeder 10x in France, 5x in Great Britain; record Prix de Diane winner","","Agent research"],
]
H4 = ["Entity/Asset","Type","Location","Address","Notable Horses","Est. Value","Source"]
row_start = ws.max_row + 1
for i, row in enumerate(new_horses):
    ws.append(row); dat(ws, row_start+i, len(H4))

# ═══ FINANCIAL_DETAIL additions ═══
ws = wb["FINANCIAL_DETAIL"]
H = ["Entity","Category","Metric","Value","Year","Currency/USD Eq.","Location","Source","Notes"]
new_fin = [
    ["Bell Island","Real Estate","Purchase Price","$100,000,000","2009","$100M","Exuma, Bahamas","Agent research","349-acre private island; offshore company structure"],
    ["Bell Island","Real Estate","Renovation Cost","$8,000,000","~2010","$8M","Exuma, Bahamas","Agent research","3 guest cottages renovated"],
    ["Costa Smeralda","Real Estate","Prime Residential Price (2023)","€12,500 / m²","2023","~$13,500/m²","Porto Cervo, Sardinia","Agent research","Aga Khan IV pioneered development from 1961"],
    ["Alamshar Yacht","Asset","Sold Price (post-death)","","2025-12","","Cayman Islands","Agent research","Sold after AK IV's death; 6 gas turbines, Pininfarina design"],
    ["Arqana Auction House","Business","Majority Shareholder","","2006","","Deauville, France","Agent research","French thoroughbred auction house; AK IV majority owner"],
    ["Thoroughbred Operation","Scale","Racehorses in training","~600","2024","","France + Ireland","Agent research","Largest racing/breeding operation in France"],
    ["Thoroughbred Operation","Scale","Stud Farms","8","2024","","France + Ireland","Agent research","Across Europe"],
]
row_start = ws.max_row + 1
for i, row in enumerate(new_fin):
    ws.append(row); dat(ws, row_start+i, len(H))

wb.save(path)
print(f"Final update complete: {path}")
print(f"Sheets: {len(wb.sheetnames)} — {wb.sheetnames}")
