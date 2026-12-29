import json, os, re, sys, urllib.parse, urllib.request
from collections import defaultdict

API = "https://callofduty.fandom.com/api.php?format=json&formatversion=2&"
CACHE = sys.argv[1] if len(sys.argv) > 1 else "cod-cache"
OUT = sys.argv[2] if len(sys.argv) > 2 else "assets/cod.json"

HERE = os.path.dirname(os.path.abspath(__file__))
IMAGES = json.load(open(os.path.join(HERE, "cod_images.json"), encoding="utf8"))
PICTURES = set(json.load(open(os.path.join(HERE, "../assets/armes.json"))))

GAMES = [
    ("mw4", "Call of Duty: Modern Warfare 4", ["MW4"]),
    ("bo7", "Call of Duty: Black Ops 7", ["BO7"]),
    ("bo6", "Call of Duty: Black Ops 6", ["BO6"]),
    ("mwiii", "Call of Duty: Modern Warfare III", ["MWIII", "MW3R"]),
    ("mwii", "Call of Duty: Modern Warfare II", ["MWII"]),
    ("vg", "Call of Duty: Vanguard", ["VG", "VGD", "Vanguard"]),
    ("cw", "Call of Duty: Black Ops Cold War", ["BOCW", "CW"]),
    ("mw19", "Call of Duty: Modern Warfare (2019)", ["MW2019", "MW", "MW19"]),
    ("wwii", "Call of Duty: WWII", ["WWII"]),
    ("mwr", "Call of Duty: Modern Warfare Remastered", ["MWR"]),
    ("iw", "Call of Duty: Infinite Warfare", ["IW"]),
    ("bo3", "Call of Duty: Black Ops III", ["BO3", "BOIII"]),
    ("aw", "Call of Duty: Advanced Warfare", ["AW"]),
    ("ghosts", "Call of Duty: Ghosts", ["CoDG", "CODG"]),
    ("bo2", "Call of Duty: Black Ops II", ["BOII", "BO2"]),
    ("mw3", "Call of Duty: Modern Warfare 3", ["MW3"]),
    ("bo1", "Call of Duty: Black Ops", ["BO"]),
    ("mw2", "Call of Duty: Modern Warfare 2", ["MW2"]),
    ("waw", "Call of Duty: World at War", ["WaW", "WAW"]),
    ("cod4", "Call of Duty 4: Modern Warfare", ["CoD4", "COD4"]),
    ("cod2", "Call of Duty 2", ["CoD2"]),
    ("uo", "Call of Duty: United Offensive", ["UO"]),
    ("cod1", "Call of Duty", ["CoD", "CoD1"]),
]
META = {'mw4': (2026, 4435490), 'bo7': (2025, 3606480), 'bo6': (2024, 4384550), 'mwiii': (2023, 3595270), 'mwii': (2022, 3595230), 'vg': (2021, 1985820), 'cw': (2020, 1985810), 'mw19': (2019, 2000950), 'wwii': (2017, 476600), 'mwr': (2016, 393080), 'iw': (2016, 292730), 'bo3': (2015, 311210), 'aw': (2014, 209650), 'ghosts': (2013, 209160), 'bo2': (2012, 202970), 'mw3': (2011, 42680), 'bo1': (2010, 42700), 'mw2': (2009, 10180), 'waw': (2008, 10090), 'cod4': (2007, 7940), 'cod2': (2005, 2630), 'uo': (2004, 2640), 'cod1': (2003, 2620)}
GUNS = [("ar", ["Assault Rifles"]), ("smg", ["Submachine Guns"]), ("br", ["Battle Rifles", "Tactical Rifles"]), ("rifle", ["Rifles", "Bolt-Action Rifles"]), ("lmg", ["Light Machine Guns", "Machine Guns"]), ("shotgun", ["Shotguns"]), ("dmr", ["Marksman Rifles"]), ("sniper", ["Sniper Rifles"]), ("pistol", ["Handguns", "Machine Pistols"]), ("launcher", ["Launchers", "Rocket Launchers"]), ("melee", ["Melee Weapons"])]
KITS = [("p1", ["Tier 1 Perks", "Basic Perks", "Speed Perks", "Handling Perks"]), ("p2", ["Tier 2 Perks", "Bonus Perks", "Stealth Perks", "Awareness Perks"]), ("p3", ["Tier 3 Perks", "Ultimate Perks", "Resistance Perks", "Equipment Perks", "Elite Perks"]), ("lethal", ["Lethal Equipment"]), ("tactical", ["Tactical Equipment"]), ("field", ["Field Upgrades"]), ("wild", ["Wildcards"]), ("streak", ["Killstreaks", "Scorestreaks", "Killstreaks and Scorestreaks"]), ("att", ["Attachments"])]


FR = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cod_fr.json"), encoding="utf8"))


def api(**k):
    q = urllib.parse.urlencode(sorted(k.items()))
    f = os.path.join(CACHE, str(abs(hash_(q))) + ".json")
    if os.path.exists(f):
        return json.load(open(f, encoding="utf8"))
    r = urllib.request.Request(API, data=q.encode(), headers={"User-Agent": "Kairo/0.7"})
    d = json.load(urllib.request.urlopen(r, timeout=60))
    json.dump(d, open(f, "w", encoding="utf8"))
    return d


def hash_(s):
    import hashlib
    return int(hashlib.sha1(s.encode()).hexdigest()[:15], 16)


def members(cat):
    d = api(action="query", list="categorymembers", cmtitle="Category:" + cat, cmlimit=500, cmnamespace=0)
    return [x["title"] for x in d["query"]["categorymembers"]]


def texts(titles):
    out = {}
    for i in range(0, len(titles), 25):
        d = api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(titles[i:i + 25]))
        for p in d["query"]["pages"]:
            if p.get("revisions"):
                out[p["title"]] = p["revisions"][0]["slots"]["main"]["content"]
    return out


def clean(s):
    s = re.sub(r"(?s)<!--.*?-->|<ref[^>]*/>|<ref.*?</ref>|<gallery.*?</gallery>", "", s)
    s = re.sub(r"(?i)<br\s*/?>", ", ", s)
    s = re.sub(r"<[^>]+>", "", s)
    s = re.sub(r"\[\[(?:File|Image):[^\]]*\]\]", "", s)
    s = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", s)
    for _ in range(3):
        s = re.sub(r"\{\{(?:w|W)\|(?:[^{}|]*\|)?([^{}|]*)\}\}", r"\1", s)
        s = re.sub(r"\{\{[^{}]*\}\}", "", s)
    s = s.replace("'''", "").replace("''", "").replace("&nbsp;", " ").replace("×", "x")
    return re.sub(r"\s+", " ", s).strip(" ,|")


def box(t, at):
    depth, i, parts, start = 0, at, [], at + 2
    link = 0
    while i < len(t):
        two = t[i:i + 2]
        if two == "{{":
            depth += 1; i += 2; continue
        if two == "}}":
            depth -= 1
            if depth == 0:
                parts.append(t[start:i]); break
            i += 2; continue
        if two == "[[":
            link += 1; i += 2; continue
        if two == "]]":
            link = max(0, link - 1); i += 2; continue
        if t[i] == "|" and depth == 1 and link == 0 and not t[start:i].count("<gallery") > t[start:i].count("</gallery"):
            parts.append(t[start:i]); start = i + 1
        i += 1
    d = {}
    for p in parts[1:]:
        k, _, v = p.partition("=")
        d[k.strip().lower()] = v.strip()
    return d


def heads(name):
    short = name.replace("Call of Duty: ", "")
    out = {name.lower(), short.lower()}
    if name == "Call of Duty: Modern Warfare (2019)":
        out |= {"call of duty: modern warfare", "modern warfare (2019)"}
    if name == "Call of Duty: United Offensive":
        out |= {"united offensive"}
    if name == "Call of Duty":
        out |= {"call of duty and call of duty: united offensive", "call of duty (2003)"}
    return out


def section(t, name):
    want = heads(name)
    marks = [(m.start(), m.end(), len(m[1]), clean(m[2]).lower()) for m in re.finditer(r"(?m)^(={2,4})\s*(.+?)\s*\1\s*$", t)]
    trivia = next((m[0] for m in marks if m[2] == 2 and m[3] in ("trivia", "gallery", "references")), len(t))
    best = ""
    for i, (s, e, lvl, h) in enumerate(marks):
        if s > trivia:
            break
        parts = {x.strip() for x in re.split(r",| & | and |/", h)} | {h}
        parts |= {"call of duty: " + x for x in parts}
        if want & parts:
            end = next((m[0] for m in marks[i + 1:] if m[2] <= lvl), len(t))
            if len(t[e:end]) > len(best):
                best = t[e:end]
    return best


def picture(d, sec, codes):
    raw = " ".join(d.get(k, "") for k in d if k.startswith("image") or k == "icon")
    names = re.findall(r"(?:File:|Image:)?([^\[\]|=\n<>]+\.(?:png|jpg|webp))", raw, re.I)
    names = [re.sub(r"^\s*(File|Image):", "", n).strip().replace("_", " ") for n in names]
    for c in codes:
        for n in names:
            if re.search(rf"(?<![A-Za-z0-9]){re.escape(c)}(?![A-Za-z0-9])", n, re.I):
                return n
    more = [x.strip().replace("_", " ") for x in re.findall(r"File:([^\[\]|\n<>]+\.(?:png|jpg|webp))", sec, re.I)]
    for c in codes:
        for n in more:
            if re.search(rf"(?<![A-Za-z0-9]){re.escape(c)}(?![A-Za-z0-9])", n, re.I) and re.search("icon|gunsmith|menu|model|side", n, re.I):
                return n
    return names[0] if names else ""


def sentence(sec):
    m = re.search(r"\{\{Quote\|(.*?)\|[^|{}]*(?:description|Description|Create|Gunsmith|menu)[^{}]*\}\}", sec, re.S)
    if m:
        return clean(m[1])[:240]
    body = re.sub(r"(?s)\{\|.*?\|\}", "", sec)
    while True:
        new = re.sub(r"(?s)\{\{(?![wW]\|)[^{}]*\}\}", "", body)
        if new == body:
            break
        body = new
    for line in body.splitlines():
        line = clean(line)
        if len(line) > 40 and " = " not in line and "Category:" not in line and not line.startswith(("=", "*", "|", "!", "{", ":", "#")):
            cut = re.match(r"(.{40,260}?[.!?])(\s|$)", line)
            return cut[1] if cut else line[:240]
    return ""


def entry(title, t, name, codes, gun):
    sec = section(t, name)
    only = not sec
    zone = sec or t
    at = [m.start() for m in re.finditer(r"\{\{\s*Infobox", zone)]
    d = box(zone, at[0]) if at else {}
    if not d and not only:
        top = [m.start() for m in re.finditer(r"\{\{\s*Infobox", t[:3000])]
        d = box(t, top[0]) if top else {}
    label = clean(d.get("name", "")).split(", ")[0]
    label = re.sub(r"\s*\((SP|MP|Campaign|Multiplayer)[^)]*\)", "", label).strip()
    if not label or len(label) > 34:
        label = re.sub(r"\s*\([^)]*\)$", "", title)
    pic = picture(d, zone[:12000], codes)
    mine = not only or any(re.search(rf"(?<![A-Za-z0-9]){re.escape(c)}(?![A-Za-z0-9])", pic, re.I) for c in codes) or len(re.findall(r"\|", (re.match(r"\{\{game\|[^}]*\}\}", t, re.I) or [""])[0])) == 1
    e = {"n": label, "p": title, "i": pic}
    s = sentence(zone)
    if s:
        e["d"] = s
    if gun and mine:
        e.update(numbers(d, name, s))
    if d.get("weapons"):
        e["w"] = clean(d["weapons"])[:200]
        e["t"] = clean(d.get("type", ""))[:40]
    return e


def one(v):
    parts = [x.strip(" ·:") for x in v.split(", ")]
    parts = [x for x in parts if re.search(r"\d", x)] or [""]
    best = next((x for x in parts if re.search(r"\(MP|Multiplayer|MP\)", x)), parts[0])
    return re.sub(r"\s*\([^)]*\)?", "", best).strip(" ·:,")


def numbers(d, name, text):
    get = lambda k: one(clean(d.get(k, "")))
    out = {}
    m = re.match(r"(\d+(?:\.\d+)?(?:\s*[-–]\s*\d+(?:\.\d+)?)?)", get("damage"))
    if m:
        out["dmg"] = re.sub(r"\s*[-–]\s*", "-", m[1])
    m = re.search(r"\d{2,4}", get("rof").replace(",", "")) or re.search(r"(\d{3,4})\s*RPM", text)
    if m:
        out["rpm"] = int(re.search(r"\d+", m[0])[0])
    m = re.search(r"\d+", get("magazine"))
    if m and int(m[0]):
        out["mag"] = int(m[0])
    more = re.search(r"\(([\d, and]+) with", clean(d.get("magazine", "")))
    if more:
        out["mags"] = [int(x) for x in re.findall(r"\d+", more[1])]
    m = re.search(r"\d+\.\d+|\d+", get("reload"))
    if m and float(m[0]) < 15:
        out["load"] = float(m[0])
    raw = clean(d.get("level", ""))
    short = name.replace("Call of Duty: ", "").lower()
    for part in raw.split("), ") if raw.count("), ") else [raw]:
        game = re.search(r"\(((?:modern warfare|black ops|warzone|vanguard|cold war)[^)]*)\)?", part, re.I)
        if game and game[1].lower() != short:
            continue
        m = re.search(r"(?:Level|Rank) (\d+)", part)
        if m:
            out["lvl"] = int(m[1])
        elif re.search(r"season|battle pass", part, re.I):
            out["pass"] = 1
        break
    fire = clean(d.get("fire", "")).lower()
    for k, w in (("burst", "burst"), ("auto", "auto"), ("bolt", "bolt"), ("pump", "pump"), ("semi", "semi"), ("lever", "lever")):
        if w in fire.split(",")[0].replace("semi-auto", "semi"):
            out["fire"] = k
            break
    return out


def header(app):
    f = os.path.join(CACHE, f"app-{app}.txt")
    if not os.path.exists(f):
        d = json.load(urllib.request.urlopen(f"https://store.steampowered.com/api/appdetails?appids={app}&filters=basic", timeout=20))
        open(f, "w").write((d[str(app)].get("data") or {}).get("header_image", "").split("?")[0])
    return open(f).read()


def steam(app, name, back):
    f = os.path.join(CACHE, f"assets-{app}.json")
    if not os.path.exists(f):
        q = {"ids": [{"appid": app}], "context": {"language": "english", "country_code": "FR"}, "data_request": {"include_assets": True}}
        d = json.load(urllib.request.urlopen("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=" + urllib.parse.quote(json.dumps(q)), timeout=20))
        json.dump(d["response"]["store_items"][0].get("assets") or {}, open(f, "w"))
    d = json.load(open(f))
    path = next((d[n] for n in (name + "_2x", name, "hero_capsule_2x" if name == "library_capsule" else "raw_page_background") if d.get(n)), "")
    return "https://shared.akamai.steamstatic.com/store_item_assets/" + d["asset_url_format"].split("?")[0].replace("${FILENAME}", path) if path else back


def image(kind, name):
    rules = IMAGES["kind"].get(kind) or IMAGES["streak" if kind == "streak" else "gear"]
    if kind in ("lethal", "tactical", "field", "streak"):
        rules = IMAGES["photo"]["streak" if kind == "streak" else "gear"] + rules
    several = IMAGES["default"][kind]
    s = next((i for r, i in rules if re.search(r, name, re.I)), None) or several[sum(name.encode()) % len(several)]
    if s.startswith("i-"):
        s = s.lower().replace("_", "-")
    while s not in PICTURES:
        s = IMAGES["fallback"][s]
    return s


def main():
    os.makedirs(CACHE, exist_ok=True)
    plan, pages = {}, set()
    for key, name, codes in GAMES:
        kinds = {}
        for k, cats in GUNS + KITS:
            seen = []
            for c in cats:
                for t in members(f"{name} {c}"):
                    if t not in seen and "/" not in t and ":" not in t:
                        seen.append(t)
            cut = set(members(f"{name} Cut Weapons")) | set(members(f"{name} Unusable Weapons")) if k in dict(GUNS) else set()
            seen = [t for t in seen if t not in cut]
            if k == "att" and len(seen) > 60:
                seen = []
            if seen:
                kinds[k] = seen
                pages.update(seen)
        plan[key] = kinds
    print(len(pages), "pages")
    text = texts(sorted(pages))
    out = {}
    generic = {"Assault Rifle", "Submachine Gun", "Light Machine Gun", "Shotgun", "Sniper Rifle", "Handgun", "Launcher", "Marksman Rifle", "Battle Rifle", "Pistol", "Attachment", "Perk", "Killstreak", "Lethal", "Tactical", "Equipment", "Field Upgrade", "Universal Attachments"}
    for key, name, codes in GAMES:
        g = {}
        for k, titles in plan[key].items():
            rows = [entry(t, text[t], name, codes, k in dict(GUNS)) for t in titles if t in text and t not in generic]
            rows = [e for e in rows if "set to appear" not in e.get("d", "") and (key != "mw4" or not (k == "att" and e.get("t") != "Apex") and e["p"] not in ("Bottle", "Snowball", "Fists"))]
            for e in rows:
                if e["n"].startswith("Call of Duty: "):
                    e["n"] = e["p"]
                if key == "mw4" and (e["p"] in FR or e["n"] in FR):
                    e["f"] = FR.get(e["p"]) or FR[e["n"]]
            g[k] = sorted(rows, key=lambda e: e["n"].lower())
            for e in rows:
                e.pop("i")
                e["s"] = image(k, e["n"])
        guns = {e["n"]: e["s"] for k in g if k in dict(GUNS) for e in g[k]}
        for e in g.get("att", []):
            e["s"] = guns.get(e.get("w"), e["s"])
        out[key] = g
    for key, name, _ in GAMES:
        year, app = META[key]
        out[key] = {"name": name.replace("Call of Duty: ", "") if key not in ("cod1", "cod2", "cod4") else name, "year": year, "app": app, "head": header(app), "art": steam(app, "library_capsule", header(app)), "hero": steam(app, "library_hero", header(app)), **out[key]}
    json.dump({"games": out}, open(OUT, "w", encoding="utf8"), ensure_ascii=False, separators=(",", ":"))
    print(os.path.getsize(OUT), "octets")
    for key, g in out.items():
        print(key, g["name"], bool(g["head"]), {k: (len(v), sum("dmg" in e for e in v)) for k, v in g.items() if isinstance(v, list)})


main()
