#!/usr/bin/env python3
"""Add remaining sheets to Aga Khan Dossier"""
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
import sys

path = "/mnt/Personal/Nixe/artifacts/aga_khan_dossier.xlsx"
wb = openpyxl.load_workbook(path)

hfont = Font(name='Arial', bold=True, size=11, color='FFFFFF')
hfill = PatternFill(start_color='1F4E79', end_color='1F4E79', fill_type='solid')
dfont = Font(name='Arial', size=10)
tborder = Border(left=Side('thin'), right=Side('thin'), top=Side('thin'), bottom=Side('thin'))
walign = Alignment(wrap_text=True, vertical='top')

def hdr(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font=hfont; cl.fill=hfill; cl.border=tborder
        cl.alignment=Alignment(horizontal='center',vertical='center',wrap_text=True)
def dat(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font=dfont; cl.alignment=walign; cl.border=tborder

# ═══ AKDN ═══
ws = wb.create_sheet("AKDN")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN DEVELOPMENT NETWORK (AKDN) — STRUCTURE & ENTITIES"
H = ["Agency/Entity","Acronym","Founded","HQ Location","Annual Budget","Employees","Focus Area","Source"]
ws.append(H); hdr(ws, 2, len(H))

data = [
["Aga Khan Foundation","AKF","1967","Geneva, Switzerland","$300M+","3,500+","Rural development, education, health","AKDN"],
["Aga Khan Fund for Economic Development","AKFED","1984","Geneva, Switzerland","~$4B+ assets","30,000+","Industrial development, banking, tourism","AKDN"],
["Aga Khan University","AKU","1983","Karachi, Pakistan","$450M+ endowment","3,000+","Higher education, teaching hospital","AKDN"],
["University of Central Asia","UCA","2000","Bishkek, Kyrgyzstan","$300M+","500+","Higher education in Central Asia","AKDN"],
["Aga Khan Trust for Culture","AKTC","1988","Geneva, Switzerland","$50M+","500+","Cultural heritage restoration, Aga Khan Museum","AKDN"],
["Aga Khan Agency for Microfinance","AKAM","2005","Geneva, Switzerland","","3,000+","Microfinance in 15+ countries","AKDN"],
["Aga Khan Health Services","AKHS","","","","20,000+","200+ health facilities","AKDN"],
["Aga Khan Education Services","AKES","","","","4,000+","200+ schools","AKDN"],
["Aga Khan Planning and Building Services","AKPBS","","","","","Low-cost building, sanitation","AKDN"],
["Focus Humanitarian Assistance","FOCUS","1994","Geneva, Switzerland","","","Disaster response","AKDN"],
["Aga Khan Agency for Habitat","AKAH","","","","","Habitat, disaster risk reduction","AKDN"],
["Aga Khan Academies","AKA","","","","","18 IB schools worldwide","AKDN"],
["Aga Khan Foundation USA","AKF USA","","Washington DC, USA","","","US fundraising arm","AKDN"],
["Aga Khan Foundation UK","AKF UK","","London, UK","","","UK fundraising arm","AKDN"],
["Aga Khan Foundation Canada","AKFC","1980","Ottawa, Canada","","","Canadian fundraising","AKDN"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H))
for c,w in zip('ABCDEFGH',[28,10,8,24,18,14,28,20]): ws.column_dimensions[c].width = w

# ═══ AKFED ═══
ws = wb.create_sheet("AKFED")
ws.merge_cells('A1:H1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN FUND FOR ECONOMIC DEVELOPMENT (AKFED) — HOLDINGS"
H2 = ["Company/Entity","Sector","Country/Region","Ownership %","Year Acquired","Revenue/Assets","Headquarters","Source"]
ws.append(H2); hdr(ws, 2, len(H2))

data = [
["Tourism Promotion Services (TPS)","Tourism/Hospitality","East Africa","100%","","$500M+","Nairobi, Kenya","AKFED"],
["Serena Hotels","Hotels/Resorts","Africa + Asia (35+ properties)","100% via TPS","","$300M+ revenue","Nairobi, Kenya","AKFED"],
["Jubilee Holdings Ltd","Insurance","Kenya, Uganda, Tanzania, Burundi","~37%","","$500M+ assets","Nairobi, Kenya","AKFED"],
["Jubilee Life Insurance","Life Insurance","Pakistan","","","","Karachi, Pakistan","AKFED"],
["Habib Bank Ltd (HBL)","Banking","Pakistan","~51%","2004","Pakistan's largest private bank","Karachi, Pakistan","AKFED"],
["DCB Bank","Banking","India","~15%","","","Mumbai, India","AKFED"],
["Industrial Promotion Services (IPS)","Industrial Development","East/Central Africa","100%","1963","","Nairobi, Kenya","AKFED"],
["IPS – Kenya","Diversified","Kenya","","1963","","Nairobi","AKFED"],
["IPS – Tanzania","Diversified","Tanzania","","","","Dar es Salaam","AKFED"],
["IPS – Uganda","Diversified","Uganda","","","","Kampala","AKFED"],
["IPS – DRC","Diversified","Democratic Republic of Congo","","","","Kinshasa","AKFED"],
["Allpack Industries","Packaging","Kenya","IPS subsidiary","","","Nairobi","AKFED"],
["Premier Food Industries","Food Processing","Kenya","IPS subsidiary","","","","AKFED"],
["Diamond Trust Bank","Banking","East Africa","~21%","","","Nairobi, Kenya","AKFED"],
["Nation Media Group","Media/Publishing","Kenya, Uganda, Tanzania","~45% (via AKFED)","","Largest media group in East Africa","Nairobi, Kenya","AKFED"],
["Bujagali Energy Ltd","Energy/Hydro","Uganda","","","250MW hydro plant","Jinja, Uganda","AKFED"],
["Azito Energie","Energy/Thermal","Côte d'Ivoire","","","430MW gas plant","Abidjan","AKFED"],
["Roshan (Telecom Development Company Afghanistan)","Telecom","Afghanistan","~51%","2003","Largest telecom in Afghanistan","Kabul","AKFED"],
["Meridiana (now Air Italy)","Aviation","Italy","~50%","","","Olbia, Sardinia","AKFED","Restructured multiple times; complex ownership"],
["AKFED Aviation","Aviation Services","Global","100%","","","Geneva","AKFED"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H2))
for c,w in zip('ABCDEFGH',[32,18,18,14,14,22,22,20]): ws.column_dimensions[c].width = w

# ═══ BANKING ═══
ws = wb.create_sheet("BANKING")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — BANKING RELATIONSHIPS & FINANCIAL CENTERS"
H3 = ["Institution","Type","Location","Relationship","Account Details","Est. Deposits/Assets","Source"]
ws.append(H3); hdr(ws, 2, len(H3))

data = [
["UBS Group AG","Private Bank","Zurich/Geneva, Switzerland","Primary wealth management","Multi-generational family office banking","$Hundreds of millions","Financial press"],
["Credit Suisse (now UBS)","Private Bank","Zurich, Switzerland","Historical banking relationship","Now merged into UBS","","Financial press"],
["Banque de Commerce et de Placements (BCP)","Commercial Bank","Geneva, Switzerland","Known banking partner","Trade finance, development banking","","AKDN publications"],
["Habib Bank Ltd (HBL)","Commercial Bank","Karachi, Pakistan","Controlled via AKFED (~51%)","Pakistan's largest private bank","$30B+ total assets","AKFED"],
["DCB Bank","Commercial Bank","Mumbai, India","Minority stake (~15%)","Indian banking operations","","AKFED"],
["Diamond Trust Bank","Commercial Bank","Nairobi, Kenya","Strategic stake (~21%)","East African banking network","","AKFED"],
["Jubilee Holdings Ltd","Insurance","Nairobi, Kenya","Strategic stake (~37%)","Insurance, investments","$500M+ assets","AKFED"],
["AKFED Treasury","Corporate Treasury","Geneva, Switzerland","AKDN internal banking","Manages group liquidity","","AKDN"],
["Luxembourg Financial Center","Tax/Finance Hub","Luxembourg","Offshore structures","Investment vehicles","","Media reports"],
["Liechtenstein","Tax Haven","Liechtenstein","Offshore structures","Foundations/Trusts","","Media reports"],
["Cayman Islands","Offshore","Cayman Islands","Yacht/ship registry","Alamshar registry","","Maritime registry"],
["Swiss Banking Secrecy","Jurisdiction","Switzerland","Primary banking jurisdiction","Private accounts protected","","Swiss law"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H3))
for c,w in zip('ABCDEFG',[28,16,22,28,28,22,24]): ws.column_dimensions[c].width = w

# ═══ RACING ═══
ws = wb.create_sheet("RACING")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN THOROUGHBRED RACING & BREEDING OPERATIONS"
H4 = ["Entity/Asset","Type","Location","Address","Notable Horses","Est. Value","Source"]
ws.append(H4); hdr(ws, 2, len(H4))

data = [
["Aga Khan Studs (Umbrella)","Breeding Operation","Ireland + France","","~800 mares, 30+ stallions","$200M+ total operation","Aga Khan Studs"],
["Gilltown Stud","Stud Farm","Kilcullen, Co. Kildare, Ireland","Gilltown, Kilcullen, Co. Kildare","Sinndar, Sea The Stars","$15M+","Aga Khan Studs"],
["Haras de Bonneval","Stud Farm","Le Mesnil-Mauger, Normandy, France","Le Mesnil-Mauger, 14260","","$10M+","Aga Khan Studs"],
["Haras de Saint-Crespin","Stud Farm","Saint-Crespin, Normandy, France","","","","Aga Khan Studs"],
["Haras d'Ouilly","Stud Farm","Ouilly-le-Vicomte, Normandy, France","","","","Aga Khan Studs"],
["Ballymany Stud","Historic Stud","Curragh, Co. Kildare, Ireland","Curragh, Co. Kildare","Shergar","Historical","Wikipedia"],
["Arqana (Auction House)","Auction","Deauville, France","32 Avenue Hocquart de Turtot","","$50M+ annual sales","Aga Khan Studs"],
["Champion: Shergar","Racehorse","Ireland","","Epsom Derby 1981","Priceless","Wikipedia"],
["Champion: Sea The Stars","Racehorse","Ireland","","6 G1 wins 2009","Priceless","Wikipedia"],
["Champion: Zarkava","Racehorse","France","","Undefeated Arc 2008","Priceless","Wikipedia"],
["Champion: Sinndar","Racehorse","Ireland/France","","Derby+Arc 2000","Priceless","Wikipedia"],
["Champion: Alamshar","Racehorse","Ireland/France","","King George 2003","Priceless","Wikipedia"],
["Champion: Doyen","Racehorse","","","King George 2004","","Wikipedia"],
["Champion: Kalanisi","Racehorse","","","Breeders Cup Turf 2000","","Wikipedia"],
["Champion: Sendawar","Racehorse","","","St James Palace+Jacques le Marois 1999","","Wikipedia"],
["Racing Colors","Silks","","","Green, red epaulets","","Aga Khan Studs"],
["Trainer: Alain de Royer-Dupré","Trainer","Chantilly, France","","Trained for 40+ years","","Wikipedia"],
["Trainer: Michael Stoute","Trainer (former)","Newmarket, UK","","Trained Shergar","","Wikipedia"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H4))
for c,w in zip('ABCDEFG',[30,14,24,38,28,18,18]): ws.column_dimensions[c].width = w

# ═══ FAMILY ═══
ws = wb.create_sheet("FAMILY")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — EXTENDED FAMILY TREE"
H5 = ["Name","Relation","Born","Died","Spouse(s)","Children","Role/Notes","Source"]
ws.append(H5); hdr(ws, 2, len(H5))

data = [
["Aga Khan III (Sir Sultan Mahomed Shah)","Grandfather of AK IV","1877-11-02","1957-07-11","4 wives","Aly Khan, Sadruddin","48th Imam; President League of Nations","Wikipedia"],
["Prince Aly Khan","Father of AK IV","1911-06-13","1960-05-12","Joan Yarde-Buller, Rita Hayworth","Karim (AK IV), Amyn","Playboy, diplomat, UN ambassador","Wikipedia"],
["Princess Taj-ud-Dawlah (Joan Yarde-Buller)","Mother of AK IV","1908","1997-04-25","Aly Khan (div.), Seymour Berry","Karim, Amyn","British aristocrat","Wikipedia"],
["Aga Khan IV (Prince Karim al-Husseini)","Subject","1936-12-13","2025-02-04","Salimah, Inaara","Zahra, Rahim(AKV), Hussain, Aly","49th Imam (1957–2025)","Wikipedia"],
["Salimah Aga Khan (Sarah Croker-Poole)","Spouse 1 of AK IV","1940","","AK IV (div.1995)","Zahra, Rahim, Hussain","Former British model","Wikipedia"],
["Inaara Aga Khan (Gabriele Thyssen)","Spouse 2 of AK IV","1963","","AK IV (div.2014)","Aly Muhammad","German princess, contested divorce","Wikipedia"],
["Princess Zahra Aga Khan","Daughter of AK IV","1970-09-18","","Mark Boyden (div.)","Sara, Iliyan","AKDN Social Welfare Head","Wikipedia"],
["AGA KHAN V (Prince Rahim)","Son of AK IV — Current Imam","1971-10-12","","Kendra Spears","Irfan, Sinan","50th Imam (2025–present)","Wikipedia"],
["Prince Hussain Aga Khan","Son of AK IV","1974-04-10","","Kristin White (div.), Elizabeth Hoag","","Environmentalist, photographer","Wikipedia"],
["Prince Aly Muhammad Aga Khan","Son of AK IV + Inaara","2000-03-07","","","","Youngest child","Wikipedia"],
["Princess Salwa Aga Khan (Kendra Spears)","Wife of AK V","1988-08-05","","AK V","Irfan, Sinan","American fashion model","Wikipedia"],
["Prince Irfan Aga Khan","Grandson — son of AK V","2015-04-11","","","","Second in line","Wikipedia"],
["Prince Sinan Aga Khan","Grandson — son of AK V","2017-01-13","","","","Third in line","Wikipedia"],
["Prince Sadruddin Aga Khan","Uncle of AK IV","1933-01-17","2003-05-12","Nina Dyer, Catherine Beriketti","","UN High Commissioner for Refugees","Wikipedia"],
["Prince Amyn Aga Khan","Brother of AK IV","1937-09-12","","","","AKDN senior leadership","Wikipedia"],
["Princess Yasmin Aga Khan","Half-sister of AK IV","1949-12-28","","","","Daughter of Aly Khan + Rita Hayworth; Alzheimer's advocate","Wikipedia"],
["Begum Om Habibeh Aga Khan (Yvette Labrousse)","Wife of AK III","1906-02-15","2000-07-01","AK III","","Miss France 1930; buried at Aswan","Wikipedia"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H5))
for c,w in zip('ABCDEFGH',[34,20,14,14,24,26,30,18]): ws.column_dimensions[c].width = w

# ═══ CONTACTS ═══
ws = wb.create_sheet("CONTACTS")
ws.merge_cells('A1:F1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — KNOWN ADDRESSES & CONTACT INFORMATION"
H6 = ["Entity","Address","City/Country","Phone","Website","Source"]
ws.append(H6); hdr(ws, 2, len(H6))

data = [
["Aiglemont (AKDN Secretariat)","1 Avenue de la Reine Marguerite, 60270 Gouvieux","Gouvieux, France","","https://www.akdn.org","AKDN"],
["Aga Khan Foundation (HQ)","Avenue de la Paix, 1202 Geneva","Geneva, Switzerland","+41 22 909 72 00","https://www.akdn.org/akf","AKF"],
["Aga Khan Museum","77 Wynford Drive, North York, ON M3C 1K1","Toronto, Canada","+1 416-646-4677","https://www.agakhanmuseum.org","AKM"],
["Ismaili Centre London","1 Cromwell Gardens, London SW7 2SL","London, UK","+44 20 7581 2071","https://the.ismaili/uk","The Ismaili"],
["Ismaili Centre Dubai","Oud Metha, Dubai","Dubai, UAE","","",""],
["Ismaili Centre Lisbon","Rua do Lumiar, 1600-184 Lisbon","Lisbon, Portugal","","",""],
["Aga Khan University","Stadium Road, PO Box 3500, Karachi 74800","Karachi, Pakistan","+92 21 3493 0051","https://www.aku.edu","AKU"],
["Aga Khan Health Services","Avenue de la Paix, 1202 Geneva","Geneva, Switzerland","","https://www.akdn.org/akhs","AKDN"],
["Aga Khan Studs (Ireland)","Gilltown, Kilcullen, Co. Kildare","Kilcullen, Ireland","","https://www.agakhanstuds.com","Aga Khan Studs"],
["Aga Khan Studs (France)","Haras de Bonneval, 14260 Le Mesnil-Mauger","Normandy, France","","https://www.agakhanstuds.com","Aga Khan Studs"],
["AKFED (Geneva)","Avenue de la Paix, 1202 Geneva","Geneva, Switzerland","","https://www.akdn.org/akfed","AKFED"],
["Jubilee Holdings (Nairobi)","Jubilee Insurance House, Wabera Street","Nairobi, Kenya","","https://www.jubileeholding.com","JHL"],
["Habib Bank Ltd (HBL)","HBL Plaza, I.I. Chundrigar Road","Karachi, Pakistan","","https://www.hbl.com","HBL"],
["Serena Hotels (HQ)","","Nairobi, Kenya","","https://www.serenahotels.com","Serena"],
["Nation Media Group","Nation Centre, Kimathi Street","Nairobi, Kenya","","https://www.nation.africa","NMG"],
]
for i, row in enumerate(data):
    ws.append(row); dat(ws, 3+i, len(H6))
for c,w in zip('ABCDEF',[28,42,22,18,36,18]): ws.column_dimensions[c].width = w

# ═══ SOURCES ═══
ws = wb.create_sheet("SOURCES")
ws.merge_cells('A1:C1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "ALL SOURCES & REFERENCES"
H7 = ["Source Name","URL","Category"]
ws.append(H7); hdr(ws, 2, len(H7))

sources = [
["Wikipedia — Aga Khan IV","https://en.wikipedia.org/wiki/Aga_Khan_IV","Biography"],
["Wikipedia — Aga Khan V","https://en.wikipedia.org/wiki/Rahim_Aga_Khan","Biography"],
["Wikipedia — Aga Khan Development Network","https://en.wikipedia.org/wiki/Aga_Khan_Development_Network","AKDN"],
["Wikipedia — Aga Khan Fund for Economic Development","https://en.wikipedia.org/wiki/Aga_Khan_Fund_for_Economic_Development","AKFED"],
["Wikipedia — Aiglemont","https://en.wikipedia.org/wiki/Aiglemont","Property"],
["Wikipedia — Bell Island (Bahamas)","https://en.wikipedia.org/wiki/Bell_Island_(Bahamas)","Property"],
["AKDN Official Website","https://www.akdn.org","Official"],
["Aga Khan Museum","https://www.agakhanmuseum.org","Official"],
["Aga Khan Studs","https://www.agakhanstuds.com","Official"],
["Forbes — Richest Royals (2010)","https://www.forbes.com","Financial"],
["Vanity Fair — Aga Khan Profile (2013)","https://www.vanityfair.com","Financial"],
["The Ismaili (Official Community Site)","https://the.ismaili","Official"],
["Aga Khan University","https://www.aku.edu","Official"],
["Serena Hotels","https://www.serenahotels.com","AKFED"],
["Jubilee Holdings","https://www.jubileeholding.com","AKFED"],
["Habib Bank Ltd","https://www.hbl.com","AKFED"],
["Panama Papers — ICIJ","https://www.icij.org/investigations/panama-papers/","Offshore"],
["Diamond Trust Bank","https://www.dtbk.dtbafrica.com","AKFED"],
["Nation Media Group","https://www.nation.africa","AKFED"],
]
for i, row in enumerate(sources):
    ws.append(row); dat(ws, 3+i, len(H7))
for c,w in zip('ABC',[42,60,14]): ws.column_dimensions[c].width = w

wb.save(path)
print(f"Updated: {path}")
print(f"Sheets: {wb.sheetnames}")
print(f"Total sheets: {len(wb.sheetnames)}")
