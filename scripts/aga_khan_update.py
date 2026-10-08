#!/usr/bin/env python3
"""Update Aga Khan dossier with agent findings — corrections and new data"""
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
from datetime import datetime

path = "/mnt/Personal/Nixe/artifacts/aga_khan_dossier.xlsx"
wb = openpyxl.load_workbook(path)

dfont = Font(name='Arial', size=10)
tborder = Border(left=Side('thin'), right=Side('thin'), top=Side('thin'), bottom=Side('thin'))
walign = Alignment(wrap_text=True, vertical='top')
hfont = Font(name='Arial', bold=True, size=11, color='FFFFFF')
hfill = PatternFill(start_color='1F4E79', end_color='1F4E79', fill_type='solid')
yellow_fill = PatternFill(start_color='FFFFCC', end_color='FFFFCC', fill_type='solid')

def dat(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font = dfont; cl.alignment = walign; cl.border = tborder

def hdr_row(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font = hfont; cl.fill = hfill; cl.border = tborder

# ═══ CORRECTIONS TO BIO IV ═══
ws = wb["BIO IV"]
# Add new rows after existing data
new_bio_iv = [
    ["CORRECTION*","AK V Marital Status","AGENT FINDING: Prince Rahim Aga Khan (AK V) divorced Kendra Spears (Princess Salwa) in February 2022. They are NO LONGER married.","2022-02","Geneva, Switzerland","Agent research/Wikipedia","**CORRECTION to earlier data**"],
    ["NAMES/ALIASES","Full Post-Nominal Letters","GCIH NI NPk GCM KBE GCC CC CGH GCL","","","Wikipedia/Agent research","Complete post-nominal letters from all honours"],
    ["NAMES/ALIASES","Hereditary Title","His Royal Highness (HRH) — Iranian/Persian court styling","","","Agent research","Used in diplomatic circles"],
    ["FAMILY","Half-Sister","Princess Yasmin Aga Khan (b.1949) — daughter of Aly Khan + Rita Hayworth","1949-12-28","USA","Wikipedia","Alzheimer's disease advocate; founded Alzheimer's Assoc chapters"],
    ["FAMILY","Half-Brother","Patrick Guinness (b.1931) — son of mother Joan from first marriage","1931","UK/Ireland","Wikipedia","Member of Guinness brewing family"],
]
row_start = ws.max_row + 1
for i, row in enumerate(new_bio_iv):
    ws.append(row); dat(ws, row_start+i, 7)

# ═══ CORRECTIONS TO BIO V ═══
ws = wb["BIO V"]
# Fix the marital status — row with "Spouse" needs updating
for r in range(3, ws.max_row+1):
    if ws.cell(row=r, column=2).value and "Spouse" in str(ws.cell(row=r, column=2).value):
        ws.cell(row=r, column=3).value = "Princess Salwa Aga Khan (Kendra Irene Spears) — MARRIED 2013, DIVORCED FEB 2022"
        ws.cell(row=r, column=4).value = "m.2013-08-31, div.2022-02"
        ws.cell(row=r, column=7).value = "**CORRECTION: Divorced since Feb 2022**"
        for c in range(1,8): ws.cell(row=r, column=c).fill = yellow_fill

new_bio_v = [
    ["CORRECTION*","Citizenship","AGENT FINDING: Quadruple citizen — France, Portugal, Switzerland, United Kingdom","","","Agent research/Wikipedia","Four nationalities confirmed"],
    ["CORRECTION*","Current Spouse","NONE — Divorced Kendra Spears in February 2022. Currently unmarried.","2022","Geneva, Switzerland","Agent research/Wikipedia","MUST UPDATE: Previously recorded as married"],
    ["BIOGRAPHY","Installation Date","February 11, 2025","2025-02-11","Lisbon, Portugal","AKDN/Agent research","Formal installation as 50th Imam"],
    ["BIOGRAPHY","Style Granted","His Highness — granted by King Charles III","2025-02-10","UK","Agent research","Gazetted by British monarch; style for life"],
    ["HONOURS","Nishan-e-Pakistan","Pakistan's highest civilian award","2024-06-07","Islamabad, Pakistan","Agent research","Awarded by President Asif Ali Zardari"],
    ["HONOURS","Order of the Golden Heart","Kenya's highest honour (Chief of Golden Heart)","2025","Nairobi, Kenya","Agent research",""],
    ["HONOURS","Order of the Pearl of Africa","Uganda's highest honour (Grand Master)","2025","Kampala, Uganda","Agent research",""],
    ["EARLY LIFE","Childhood","Grew up between Geneva and Paris, winters in Saint-Moritz, summers in Sardinia","1970s–1980s","Switzerland/France/Italy","The Guardian","Per The Guardian (5 Feb 2025)"],
]
row_start = ws.max_row + 1
for i, row in enumerate(new_bio_v):
    ws.append(row); dat(ws, row_start+i, 7)

# ═══ NEW SHEET: FINANCIAL DETAILS ═══
ws = wb.create_sheet("FINANCIAL_DETAIL")
ws.merge_cells('A1:I1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — DETAILED FINANCIAL DATA (FROM AGENT RESEARCH)"
H = ["Entity","Category","Metric","Value","Year","Currency/USD Eq.","Location","Source","Notes"]
ws.append(H); hdr_row(ws, 2, len(H))

data = [
    ["Aga Khan IV (Personal)","Net Worth","Estimated personal wealth","$13,300,000,000","2013","~$13.3B","","Vanity Fair 2013","Vanity Fair estimate; Forbes 2009 estimated $1B"],
    ["Aga Khan IV (Personal)","Net Worth","Forbes alternative estimate","$1,000,000,000","2009","~$1B","","Forbes 2009","Listed among 15 richest 'royals'"],
    ["AKFED","Revenue","Annual revenue","$4,300,000,000","2017","$4.3B","Geneva, Switzerland","Wikipedia","Swiss SA incorporated; Bloomberg ticker 652180Z:SW"],
    ["AKFED","Employees","Total employees","47,000","2017","","Global","Wikipedia","Across 150+ companies in 15 countries"],
    ["AKDN","Budget","Annual non-profit budget","$950,000,000","2008","~$950M","","AKDN","For development activities; excludes for-profit AKFED"],
    ["AKDN","Employees","Total paid staff","96,000","2024","","30+ countries","Wikipedia/AKDN","Combined non-profit + for-profit"],
    ["COMBINED","Footprint","Total economic footprint","$40,000,000,000 – $50,000,000,000","2024","$40–50B","","Agent estimate","Across all entities (AKDN + AKFED + personal)"],
    ["Habib Bank Ltd (HBL)","Assets","Total assets","PKR 7,700,000,000,000","2025","$28B","Karachi, Pakistan","Wikipedia/HBL","Pakistan's largest private bank; AKFED-controlled"],
    ["Habib Bank Ltd (HBL)","Revenue","Annual revenue","PKR 361,100,000,000","2025","$1.3B","Karachi, Pakistan","HBL Annual Report","1,740 branches; international presence 15+ countries"],
    ["Habib Bank Ltd (HBL)","Net Income","Annual net income","PKR 66,760,000,000","2025","$240M","Karachi, Pakistan","HBL Annual Report",""],
    ["Habib Bank Ltd (HBL)","Controversy","DFS Penalty","$225,000,000","2017","$225M","USA","Wikipedia/DFS","Largest penalty on Pakistani financial institution; terror financing allegations"],
    ["Diamond Trust Bank Group","Assets","Total assets","KES 456,840,000,000","2021","$4.2B","Nairobi, Kenya","Wikipedia","Listed NSE: DTK; AKFED-related 42.6% stake"],
    ["Diamond Trust Bank Group","Revenue","Annual revenue","KES 40,210,000,000","2021","$367M","Nairobi, Kenya","Wikipedia","Presence in Kenya, Tanzania, Uganda, Burundi"],
    ["Diamond Trust Bank Group","Controversy","Criminal Summons","","2021","","Kampala, Uganda","Agent research","Top management including Aga Khan summoned"],
    ["DCB Bank","Assets","Total assets","~$10,600,000,000","2025","$10.6B","Mumbai, India","Wikipedia","480 branches; AKFED 15% stake; listed BSE/NSE"],
    ["Jubilee Holdings","Market Position","#1 Insurer Kenya market share","11.9%","2024","","Nairobi, Kenya","Wikipedia","Also #1 private insurer in Pakistan"],
    ["Jubilee Holdings","Assets","Total assets","$500,000,000+","2024","$500M+","Nairobi, Kenya","Agent research","Listed NSE; AKFED ~37% stake"],
    ["Serena Hotels","Properties","Hotel/resort properties","35","2024","","Africa + Asia","AKFED","Listed NSE via TPS (Tourism Promotion Services)"],
    ["Roshan (Telecom)","Market Position","Largest mobile operator in Afghanistan","","2024","","Kabul, Afghanistan","AKFED","100% AKFED-owned (was 51%); ~6.5M subscribers"],
    ["Nation Media Group","Market Position","Largest media group East Africa","","","","Nairobi, Kenya","AKFED","Founded 1959 by Aga Khan IV; listed NSE; ~45% stake"],
    ["AKFED","Structure","Corporate form","Swiss SA (Société Anonyme)","1984","","Geneva, Switzerland","AKFED","For-profit arm; 3 divisions: IPS, TPS, Financial Services"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H))
for c,w in zip('ABCDEFGHI',[24,14,24,24,8,18,20,18,40]): ws.column_dimensions[c].width = w

# ═══ NEW SHEET: OFFSHORE & JURISDICTIONS ═══
ws = wb.create_sheet("JURISDICTIONS")
ws.merge_cells('A1:F1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — FINANCIAL CENTERS, OFFSHORE JURISDICTIONS & TAX STRUCTURES"
H2 = ["Jurisdiction","Entity/Purpose","Type","Details","Status","Source"]
ws.append(H2); hdr_row(ws, 2, len(H2))

data = [
    ["Switzerland (Geneva)","AKDN/AKFED Global HQ","Primary Financial Hub","Avenue de la Paix 1, 1202 Genève; AKFED Swiss SA; private banking","Operational","AKDN/Wikipedia"],
    ["Switzerland (Geneva)","Personal Banking","Private Wealth","Aga Khan IV personal accounts at UBS/Credit Suisse; multi-generational family office","Historic","Financial press"],
    ["Portugal (Lisbon)","Seat of the Ismaili Imamat","Diplomatic HQ","Palacete Henrique de Mendonça; agreement with Portuguese govt 2015; tax treaty provisions","Operational","Portuguese Govt/AKDN"],
    ["Portugal (Lisbon)","Personal Residence","Private","AK IV died here Feb 2025; AK V maintains presence","Active","Wikipedia"],
    ["Bahamas","Bell Island","Private Island/Offshore","Private Caribbean island; Exuma Cays; ultra-luxury; offshore asset","Active","Wikipedia/Forbes"],
    ["Cayman Islands","Alamshar Yacht","Maritime Registry","164-ft yacht Alamshar registered in Cayman Islands; maritime tax jurisdiction","Active","Maritime records"],
    ["Luxembourg","Investment Vehicles","Offshore Fund Structures","AKDN/private investment structures likely domiciled; EU-regulated","Unconfirmed","Media speculation"],
    ["Liechtenstein","Foundations/Trusts","Offshore Trust","Potential structures for family wealth; Swiss-banking linked","Unconfirmed","Media speculation"],
    ["Mauritius","Jubilee Insurance Africa","Offshore Insurance","Insurance/reinsurance operations structured through Mauritius as Africa hub","Operational","Agent research"],
    ["UK (London)","Ismaili Centre","Cultural/Diplomatic","1 Cromwell Gardens, South Kensington; also private banking ties","Operational","AKDN"],
    ["Canada (Toronto)","Aga Khan Museum/Ismaili Centre","Cultural/Registered Charity","77 Wynford Dr; AKFC registered Canadian charity","Operational","AKDN"],
    ["USA (Washington DC)","AKF USA","Fundraising/501(c)(3)","US fundraising; registered charity","Operational","AKDN"],
    ["Pakistan (Karachi)","HBL Headquarters","Banking","HBL Plaza, I.I. Chundrigar Road; largest bank","Operational","AKFED/HBL"],
    ["Kenya (Nairobi)","East African Hub","Banking/Insurance/Media","DTB, Jubilee Holdings, Nation Media Group, Serena Hotels — 4 listed companies","Operational","AKFED"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H2))
for c,w in zip('ABCDEF',[26,28,20,50,16,18]): ws.column_dimensions[c].width = w

# Update AGENCY sheet
ws = wb["AGENCY"]
ws.append([])
ws.append(["UPDATED SHEETS","","","","","",""])
ws.append(["Sheet","Records","Description","","","",""])
updates = [
    ("FINANCIAL_DETAIL","21","Detailed financial metrics — revenues, assets, profits, controversies"),
    ("JURISDICTIONS","14","Financial centers, offshore jurisdictions, tax structures"),
    ("BIO IV","33 (+5)","Updated with post-nominal letters, half-siblings, corrections"),
    ("BIO V","34 (+8)","CORRECTED: AK V divorced Feb 2022; added honours, installation details"),
]
for s, n, d in updates:
    ws.append([s, n, d])

wb.save(path)
print(f"Updated: {path}")
print(f"Sheets ({len(wb.sheetnames)}): {wb.sheetnames}")
