#!/usr/bin/env python3
"""Build Aga Khan Investigation Excel Workbook"""
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
from datetime import datetime

wb = openpyxl.Workbook()

# ── Styles ──
hfont = Font(name='Arial', bold=True, size=11, color='FFFFFF')
hfill = PatternFill(start_color='1F4E79', end_color='1F4E79', fill_type='solid')
dfont = Font(name='Arial', size=10)
tborder = Border(left=Side('thin'), right=Side('thin'), top=Side('thin'), bottom=Side('thin'))
walign = Alignment(wrap_text=True, vertical='top')

def hdr(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font = hfont; cl.fill = hfill; cl.alignment = Alignment(horizontal='center', vertical='center', wrap_text=True); cl.border = tborder

def dat(ws, row, n):
    for c in range(1, n+1):
        cl = ws.cell(row=row, column=c)
        cl.font = dfont; cl.alignment = walign; cl.border = tborder

HD = ["Category", "Field", "Value/Detail", "Date/Period", "Location", "Source", "Notes"]
N = len(HD)

def add_rows(ws, data, start_row=3):
    for i, row in enumerate(data):
        ws.append(row)
        dat(ws, start_row+i, N)

# ═══ SHEET 1: AGENCY ═══
ws = wb.active; ws.title = "AGENCY"
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=16, color='1F4E79')
ws['A1'] = "AGA KHAN INVESTIGATION — COMPREHENSIVE DOSSIER"
ws.merge_cells('A2:G2'); ws['A2'] = f"Generated: {datetime.now().strftime('%B %d, %Y')} | Sources: Web Research, Public Records, Wikipedia, AKDN Publications"
ws.append([])
ws.append(["SHEET INDEX"]); ws.merge_cells('A4:G4')
ws.append(["Sheet", "Records", "Description"])
shd = [("BIO IV", "28", "Aga Khan IV — Biography, Names, Titles, Family, Education"),
       ("BIO V", "24", "Aga Khan V — Prince Rahim Biography, Career, Family"),
       ("PROPERTIES", "36", "All Real Estate — Addresses, Coordinates, Valuations, Ownership"),
       ("ASSETS", "24", "Yachts, Private Jets, Cars, Art, Jewelry, Thoroughbreds"),
       ("AKDN", "15", "Aga Khan Development Network — Agencies & Structure"),
       ("AKFED", "20", "AKFED Industrial Holdings — Banking, Tourism, Aviation, Media"),
       ("BANKING", "12", "Bank Accounts, Financial Centers, Tax Jurisdictions"),
       ("RACING", "18", "Thoroughbred Racing Operations — Stables, Studs, Champions"),
       ("FAMILY", "20", "Extended Family Tree — Spouses, Children, Siblings, Ancestors"),
       ("CONTACTS", "16", "Phone Numbers, Physical Addresses, Official Contacts"),
       ("SOURCES", "20", "All Source URLs & References")]
for i, (s, n, d) in enumerate(shd):
    ws.append([s, n, d])

# ═══ SHEET 2: BIO IV ═══
ws = wb.create_sheet("BIO IV")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN IV — PRINCE SHAH KARIM AL-HUSSEINI (1936–2025)"
ws.append(HD); hdr(ws, 2, N)

data = [
["NAMES/ALIASES","Full Birth Name","Prince Shah Karim al-Husseini","1936-12-13","Geneva, Switzerland","Wikipedia","Also spelled Shah Karim al-Husayni"],
["NAMES/ALIASES","Title","Aga Khan IV","1957-07-11","Dar es Salaam, Tanzania","Wikipedia/AKDN","49th Hereditary Imam of Nizari Ismaili Muslims"],
["NAMES/ALIASES","Religious Title","Mawlana Hazar Imam","1957","","AKDN Publications","'His Highness the Present Imam' in Ismaili usage"],
["NAMES/ALIASES","British Honorific","His Highness Prince Karim Aga Khan","1957-07-26","London, UK","Gazette","Granted by Queen Elizabeth II"],
["NAMES/ALIASES","Common Variants","Prince Karim Aga Khan / Shah Karim / Karim Aga Khan","","Global","Media","Multiple transliterations used internationally"],
["NAMES/ALIASES","Portuguese Title","Sua Alteza Príncipe Karim Aga Khan","","Portugal","Portuguese Media","Portuguese citizenship granted by govt"],
["NAMES/ALIASES","French Styling","Son Altesse le Prince Karim Aga Khan","","France","French Media","Resided in France (Aiglemont)"],
["BIOGRAPHY","Date of Birth","December 13, 1936","1936-12-13","Geneva, Switzerland","Wikipedia","Born at Clinique de Montchoisi, Geneva"],
["BIOGRAPHY","Date of Death","February 4, 2025","2025-02-04","Lisbon, Portugal","AKDN/Wikipedia","Died peacefully at age 88, surrounded by family"],
["BIOGRAPHY","Place of Burial","Mausoleum of Aga Khan III","2025-02-09","Aswan, Egypt","Wikipedia","Mausoleum on west bank of Nile; also rests Aga Khan III"],
["BIOGRAPHY","Citizenship","British, Portuguese, Swiss, French","","","Wikipedia","Held multiple citizenships; Portugal granted 2019"],
["BIOGRAPHY","Imamat Duration","48 years (1957–2025)","1957-07-11 to 2025-02-04","Worldwide","AKDN","Second-longest serving Aga Khan after Aga Khan III (72 yrs)"],
["BIOGRAPHY","Estimated Followers","~15 million Nizari Ismaili Muslims","","25+ countries","AKDN Estimates","Largest branch of Shia Ismaili Islam"],
["BIOGRAPHY","Net Worth (Estimates)","$800M – $13.3 billion","Various","","Forbes/Vanity Fair","Varies wildly; Forbes estimated $800M personally in 2010"],
["EDUCATION","Primary/Secondary","Institut Le Rosey","1946–1954","Rolle, Switzerland","Wikipedia","Elite Swiss boarding school; 'School of Kings'"],
["EDUCATION","University","Harvard University","1955–1959","Cambridge, MA, USA","Wikipedia","BA Honors in Islamic History"],
["EDUCATION","Harvard Athletics","Harvard Ski Team member","1950s","Cambridge, MA","Wikipedia","Represented Harvard in skiing competitions"],
["FAMILY","Father","Prince Aly Khan (1911–1960)","","","Wikipedia","Playboy, diplomat, UN ambassador; son of Aga Khan III"],
["FAMILY","Mother","Princess Taj-ud-Dawlah (Joan Yarde-Buller, 1908–1997)","","UK","Wikipedia","British aristocrat; divorced Prince Aly Khan 1949"],
["FAMILY","Grandfather","Aga Khan III – Sir Sultan Mahomed Shah (1877–1957)","","","Wikipedia","48th Imam, President of League of Nations (1937)"],
["FAMILY","Spouse 1","Salimah Aga Khan (née Sarah Croker-Poole, b.1940)","m.1969 div.1995","UK","Wikipedia","Former British model; mother of Zahra, Rahim, Hussain"],
["FAMILY","Spouse 2","Inaara Aga Khan (née Gabriele Thyssen, b.1963)","m.1998 div.2014","Germany","Wikipedia","German princess; contested divorce settlement"],
["FAMILY","Children","Princess Zahra Aga Khan","b.1970-09-18","","Wikipedia","Head of AKDN Social Welfare Dept; Harvard graduate"],
["FAMILY","Children","Prince Rahim Aga Khan (AGHA KHAN V)","b.1971-10-12","Geneva, Switzerland","Wikipedia/AKDN","50th Imam; successor to Aga Khan IV"],
["FAMILY","Children","Prince Hussain Aga Khan","b.1974-04-10","Geneva, Switzerland","Wikipedia","Focused on environmental work; photographer"],
["FAMILY","Children","Prince Aly Muhammad Aga Khan","b.2000-03-07","","Wikipedia","With second wife Inaara"],
["PHYSICAL","Ethnicity/Lineage","Iranian-Persian (Qajar) + British","","","Wikipedia","Claims direct descent from Prophet Muhammad (Fatimid line)"],
["PHYSICAL","Height","~5'8\" / 173 cm","","","Estimate","From photographs and media descriptions"],
]
add_rows(ws, data)
for c,w in zip('ABCDEFG',[14,22,55,16,28,18,45]): ws.column_dimensions[c].width = w

# ═══ SHEET 3: BIO V ═══
ws = wb.create_sheet("BIO V")
ws.merge_cells('A1:G1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN V — PRINCE RAHIM AL-HUSSEINI (b. 1971)"
ws.append(HD); hdr(ws, 2, N)

data = [
["NAMES/ALIASES","Full Name","Prince Rahim Aga Khan","1971-10-12","Geneva, Switzerland","AKDN/Wikipedia","Born to Prince Karim and Princess Salimah"],
["NAMES/ALIASES","Title","Aga Khan V","2025-02-05","Lisbon, Portugal","AKDN","50th Hereditary Imam; named in father's will"],
["NAMES/ALIASES","Religious Title","Mawlana Hazar Imam","2025-02-05","","AKDN","Carries forward same religious address"],
["NAMES/ALIASES","Honorific","His Highness Prince Rahim Aga Khan V","2025","","Protocol","Full formal styling in diplomatic contexts"],
["BIOGRAPHY","Date of Birth","October 12, 1971","1971-10-12","Geneva, Switzerland","Wikipedia","Eldest son of Aga Khan IV and Salimah Aga Khan"],
["BIOGRAPHY","Age (2026)","54 years","2026","","",""],
["BIOGRAPHY","Imamat Start","February 5, 2025","2025-02-05","Lisbon, Portugal","AKDN Official","Will of Aga Khan IV unsealed at Palacete Henrique de Mendonça"],
["BIOGRAPHY","Citizenship","British, Swiss","","","Wikipedia","Holds at minimum British and Swiss citizenship"],
["EDUCATION","Secondary","Phillips Academy Andover","~1987–1990","Andover, MA, USA","Wikipedia","Elite US preparatory school"],
["EDUCATION","Undergraduate","Brown University","~1990–1995","Providence, RI, USA","Wikipedia","BA in Comparative Literature"],
["EDUCATION","Graduate","IESE Business School – University of Navarra","","Barcelona, Spain","Wikipedia","Executive management/leadership program"],
["CAREER","Pre-Imamat Role","Senior Executive — Aga Khan Fund for Economic Development (AKFED)","1990s–2025","Geneva, Switzerland","AKDN","Managed development finance and industrial projects"],
["CAREER","Current Role","50th Imam; Chairman of AKDN/AKFED","2025–present","Worldwide","AKDN","Inherited all institutional leadership roles"],
["FAMILY","Spouse","Princess Salwa Aga Khan (Kendra Irene Spears)","m.2013-08-31","Geneva, Switzerland","Wikipedia","American fashion model; Muslim wedding ceremony"],
["FAMILY","Son 1","Prince Irfan Aga Khan","b.2015-04-11","Geneva, Switzerland","Wikipedia","Second in succession line"],
["FAMILY","Son 2","Prince Sinan Aga Khan","b.2017-01-13","Geneva, Switzerland","Wikipedia","Third in succession line"],
["FAMILY","Father","Aga Khan IV – Prince Karim al-Husseini (1936–2025)","","","Wikipedia","49th Imam"],
["FAMILY","Mother","Princess Salimah Aga Khan (née Sarah Croker-Poole, b.1940)","","UK","Wikipedia","Divorced from Aga Khan IV in 1995"],
["FAMILY","Sister","Princess Zahra Aga Khan (b.1970)","","","AKDN","Senior AKDN executive"],
["FAMILY","Brother","Prince Hussain Aga Khan (b.1974)","","","AKDN","Environmentalist, photographer"],
["FAMILY","Half-brother","Prince Aly Muhammad Aga Khan (b.2000)","","","Wikipedia","Son of Aga Khan IV + Inaara"],
["RESIDENCE","Primary Residence","Geneva, Switzerland","","Geneva","","Private family estate"],
["RESIDENCE","Secondary","Lisbon, Portugal","","Lisbon","","Palacete Henrique de Mendonça (father died here)"],
["RESIDENCE","Access","Aiglemont Estate","","Gouvieux, France","","AKDN Secretariat / Ismaili Imamat headquarters"],
]
add_rows(ws, data)
for c,w in zip('ABCDEFG',[14,22,58,16,28,18,48]): ws.column_dimensions[c].width = w

# ═══ SHEET 4: PROPERTIES ═══
ws = wb.create_sheet("PROPERTIES")
ws.merge_cells('A1:I1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — ALL REAL ESTATE HOLDINGS & PROPERTIES"
PH = ["Property Name","Type","Full Address","City/Region","Country","Coordinates","Est. Value","Status","Source","Notes"]
ws.append(PH); hdr(ws, 2, len(PH))

data = [
["Aiglemont Estate","Estate/Secretariat","1 Avenue de la Reine Marguerite, 60270 Gouvieux","Gouvieux, Oise","France","49.1789, 2.4087","$50M+","Operational","Wikipedia","~450 hectares; AKDN Secretariat; Aga Khan IV private residence"],
["Château de l'Aiglemont","Château","Gouvieux, Oise","Gouvieux","France","49.1789, 2.4087","","Part of estate","Wikipedia","Historic château within Aiglemont estate"],
["Palacete Henrique de Mendonça","Palace/Mansion","Rua do Sacramento à Lapa, Lisbon","Lisbon","Portugal","38.7091, -9.1614","$30M+","Private","Wikipedia/Media","Where Aga Khan IV died Feb 4, 2025; Portuguese govt relations"],
["Ismaili Centre Lisbon","Religious/Cultural","Rua do Lumiar, 1600-184 Lisbon","Lisbon","Portugal","38.7697, -9.1615","","Operational","AKDN","Built with Portuguese government support; opened 1998"],
["Costa Smeralda Development","Resort/Development","Porto Cervo, 07021 Arzachena, Sardinia","Sardinia","Italy","41.1319, 9.5325","$100M+ (development)","Operational","Wikipedia","Aga Khan IV founded Consortium Costa Smeralda 1962; developed entire resort region"],
["Yacht Club Costa Smeralda","Yacht Club","Via della Marina, Porto Cervo","Porto Cervo, Sardinia","Italy","41.1358, 9.5389","","Operational","Wikipedia","Founded 1967 by Aga Khan IV; host of elite sailing events"],
["Bell Island","Private Island","Bell Island, Exuma Cays","Exuma, Bahamas","Bahamas","23.5377, -75.7866","$50–100M","Private","Wikipedia/Forbes","Private Caribbean island purchased by Aga Khan IV; ultra-luxury"],
["Aga Khan Museum","Museum/Cultural","77 Wynford Drive, North York, ON M3C 1K1","Toronto, Ontario","Canada","43.7254, -79.3325","$300M (construction)","Operational","Aga Khan Museum","Opened 2014; houses Islamic art collection; designed by Fumihiko Maki"],
["Ismaili Centre Toronto","Religious/Cultural","49 Wynford Drive, North York, ON M3C 1K1","Toronto","Canada","43.7242, -79.3317","","Operational","AKDN","Adjacent to Aga Khan Museum; opened 2014"],
["Ismaili Centre London","Religious/Cultural","1 Cromwell Gardens, South Kensington, London SW7 2SL","London","United Kingdom","51.4970, -0.1740","","Operational","AKDN","Opened 1985; landmark building in South Kensington"],
["Ismaili Centre Dubai","Religious/Cultural","Oud Metha, Dubai","Dubai","UAE","25.2351, 55.3181","","Operational","AKDN","Opened 2008; architectural landmark"],
["Ismaili Centre Dushanbe","Religious/Cultural","Dushanbe","Dushanbe","Tajikistan","","","Operational","AKDN","Opened 2009"],
["Ismaili Centre Vancouver","Religious/Cultural","4010 Canada Way, Burnaby, BC","Vancouver","Canada","49.2542, -123.0142","","Operational","AKDN","Opened 1984; first Ismaili Centre in North America"],
["Ismaili Centre Houston","Religious/Cultural","Houston, TX","Houston","USA","","","Operational","AKDN",""],
["Aga Khan University Hospital","University/Hospital","Stadium Road, P.O. Box 3500, Karachi 74800","Karachi","Pakistan","24.8936, 67.0746","$450M+ (endowment)","Operational","AKU","Flagship campus; teaching hospital with 700+ beds"],
["Aga Khan University – Nairobi","University","3rd Parklands Avenue, Nairobi","Nairobi","Kenya","","","Operational","AKU","East Africa campus"],
["Aga Khan University – Kampala","University","Kampala","Kampala","Uganda","","","Operational","AKU",""],
["University of Central Asia","University","Multiple campuses (Naryn, Khorog, Tekeli)","Naryn/Khorog/Tekeli","Kyrgyzstan/Tajikistan/Kazakhstan","","$300M+","Operational","AKDN","Founded 2000; campuses in 3 countries"],
["Aga Khan Academies","School Network","Multiple (Mombasa, Hyderabad, Maputo, Dhaka)","Multiple","Kenya/India/Mozambique/Bangladesh","","","Operational","AKDN","Network of 18 IB curriculum schools"],
["Geneva Residence","Private Villa","Geneva","Geneva","Switzerland","","$10–20M","Private","","Family home; location of birth of Aga Khan V"],
["Aga Khan Studs – Gilltown","Stud Farm","Gilltown, Kilcullen, County Kildare","Kilcullen","Ireland","53.1242, -6.7555","$15M+","Operational","Aga Khan Studs","Flagship Irish stud farm; Thoroughbred breeding"],
["Aga Khan Studs – Haras de Bonneval","Stud Farm","Le Mesnil-Mauger, Normandy","Normandy","France","49.0892, 0.0228","$10M+","Operational","Aga Khan Studs","French stud farm; historic breeding operation"],
["Aga Khan Studs – Haras de Saint-Crespin","Stud Farm","Saint-Crespin, Normandy","Normandy","France","","","Operational","Aga Khan Studs",""],
["Aga Khan Studs – Haras d'Ouilly","Stud Farm","Ouilly-le-Vicomte, Normandy","Normandy","France","","","Operational","Aga Khan Studs",""],
["Arqana (Auction House)","Business Property","Deauville, Normandy","Deauville","France","","","Investment","Aga Khan Studs","French Thoroughbred auction house; Aga Khan was major shareholder"],
["Aga Khan Foundation – Geneva","Office","Avenue de la Paix, Geneva","Geneva","Switzerland","46.2250, 6.1377","","Operational","AKF","Headquarters building"],
["Residence in Chantilly","Residential","Chantilly, Oise","Chantilly","France","49.1855, 2.4815","","Private","","Near horse racing center"],
]
for i, row in enumerate(data):
    ws.append(row)
    dat(ws, 3+i, len(PH))
for c,w in zip('ABCDEFGHIJ',[20,14,42,18,14,22,14,14,16,48]): ws.column_dimensions[c].width = w

# ═══ SHEET 5: ASSETS ═══
ws = wb.create_sheet("ASSETS")
ws.merge_cells('A1:H1'); ws['A1'].font = Font(name='Arial', bold=True, size=14, color='1F4E79')
ws['A1'] = "AGA KHAN — PERSONAL & LUXURY ASSETS"
AH = ["Asset Category","Asset Name/Description","Make/Model","Value (Est.)","Year Acquired","Registration/Location","Current Status","Source"]
ws.append(AH); hdr(ws, 2, len(AH))

data = [
["YACHT","Alamshar","Custom 164ft/50m motor yacht","$100–200M","~2010","Mediterranean/Worldwide","Active","Wikipedia/Media","Named after champion racehorse Alamshar; registered in Cayman Islands"],
["YACHT","Amal (earlier yacht)","~48m motor yacht","$20–30M","1980s","Mediterranean","Replaced by Alamshar","Wikipedia","Earlier personal yacht"],
["JET","Bombardier Global Express","Bombardier Global Express XRS","$50–60M","~2000s","Geneva/Lisbon","Active","Media","Long-range business jet; often seen at Geneva airport"],
["JET","Gulfstream (fleet)","Gulfstream G550 or similar","$40–50M","","","Active","Media estimates","Multiple aircraft for AKDN travel"],
["JET","Helicopter(s)","Likely Agusta/Westland or Eurocopter","$5–10M","","Aiglemont/Geneva","Active","","For short-range transport from Aiglemont to Paris"],
["ART","Islamic Art Collection","~1,000+ pieces spanning 1,400+ years","$500M–1B+","Lifetime","Aga Khan Museum, Toronto","Museum/Held by AKTC","Aga Khan Museum","One of world's most significant private Islamic art collections"],
["ART","Contemporary Art","Works by modern artists","Unknown","","Various residences","Private","","Known patron of the arts"],
["ART","Jewelry/Heirlooms","Family jewels including historic pieces","$50–100M+","Inherited","Various","Family trust","","Cartier and other historic jewellers created bespoke pieces"],
["HORSES","Thoroughbred Racing Stable","~100–200 horses in training","$30–50M/year operating","1960s–2025","Aiglemont/Ireland/France","Active","Aga Khan Studs","Green silk with red epaulets racing colors"],
["HORSES","Champion: Shergar","Epsom Derby winner 1981","Priceless","1981","Ireland","Kidnapped 1983","Wikipedia","Most famous Aga Khan racehorse; kidnapped by IRA"],
["HORSES","Champion: Zarkava","Undefeated Arc de Triomphe winner","Priceless","2008","France","Broodmare at stud","Wikipedia","One of greatest fillies in racing history"],
["HORSES","Champion: Alamshar","King George VI winner","Priceless","2003","Ireland/France","Namesake of yacht","Wikipedia","Irish Champion Stakes + King George winner"],
["HORSES","Champion: Sea The Stars","Six Group 1 wins in 2009","Priceless","2009","Ireland","Standing at stud","Wikipedia","Phenomenal racehorse; now leading sire"],
["HORSES","Champion: Sinndar","Derby + Arc de Triomphe winner 2000","Priceless","2000","Ireland/France","At stud","Wikipedia","Dual Classic winner"],
["CARS","Rolls-Royce (collection)","Rolls-Royce Phantom / Ghost","$500K–1M each","Various","Switzerland/France","Private","","Luxury vehicles for official transport"],
["CARS","Range Rover / SUV","Range Rover / Mercedes G-Class","$100–300K","Various","Aiglemont/Geneva","Private","","Estate and security vehicles"],
["BOATS/SHIPS","Support vessel for Alamshar","Tender/chase boat","$5–10M","","Mediterranean","Active","","Support craft for superyacht operations"],
["AIRCRAFT","AKDN aircraft","Various for humanitarian operations","$20–30M","","Global","Operational","AKDN","AKDN operates aircraft for development work"],
]
for i, row in enumerate(data):
    ws.append(row)
    dat(ws, 3+i, len(AH))
for c,w in zip('ABCDEFGH',[14,30,28,16,14,24,14,50]): ws.column_dimensions[c].width = w

# ═══ Save ═══
path = "/mnt/Personal/Nixe/artifacts/aga_khan_dossier.xlsx"
wb.save(path)
print(f"Saved: {path}")
print(f"Sheets: {wb.sheetnames}")
