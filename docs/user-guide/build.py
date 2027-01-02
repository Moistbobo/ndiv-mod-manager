"""Builds the illustrated user guide:  python docs/user-guide/build.py [output folder] [version...]

lang/<code>.txt holds the words, one `key: text` line each. {name} in a text is the label `name` of
src/text.rs in that language, so the guide always names a button the way the window does. A file
that starts with `@base fr` takes the lines it lacks from fr.txt.

The versions are those of the version menu, newest first. build_all.py gives them, also to the build.py of
each older release, so these arguments must keep their meaning.
"""
import html, json, os, re, shutil, sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
GITHUB = "https://github.com/Moistbobo/ndiv-mod-manager"
LINKS = {"itch": "https://ndiv.itch.io/neverdieinvain", "releases": GITHUB + "/releases/latest", "issues": GITHUB + "/issues",
         "editordoc": GITHUB + "/blob/master/docs/mod-editor.md", "conf": "#conflicts", "multi": "#multi",
         "mail": "mailto:moistbobosub@gmail.com", "policy": GITHUB + "/blob/master/docs/data-collection-policy.md"}
# The names the manager's own language list shows.
NAMES = {"en": "English", "zh-Hans": "简体中文", "zh-Hant": "繁體中文", "ja": "日本語", "ko": "한국어", "es": "Español", "ru": "Русский",
         "pt-BR": "Português (Brasil)", "el": "Ελληνικά", "de": "Deutsch", "fr": "Français", "fr-CA": "Français (Canada)",
         "pl": "Polski", "uk": "Українська"}
THEMES = ["", "melitta", "shiori", "runnen", "brick", "tyler", "triple-t"]


def read(*path):
    with open(os.path.join(*path), encoding="utf8") as f:
        return f.read()


TEXT_RS = read(REPO, "src", "text.rs")
CODES = re.findall(r'Self::\w+ => "([\w-]+)"', TEXT_RS.split("fn code(", 1)[1].split("fn from_locale", 1)[0])
VERSION = re.search(r'(?m)^version = "(.+?)"', read(REPO, "Cargo.toml"))[1]
VERSIONS = sys.argv[2:] or [VERSION]
STRING = r'"(?:[^"\\]|\\.)*"'
LABELS = {m[1]: re.findall(STRING, m[2]) for m in re.finditer(r"(?m)^    (\w+)(?:\([^)]*\))?:\s*((?:" + STRING + r"[\s,]*)+);", TEXT_RS)}


def words(code):
    lines = read(HERE, "lang", code + ".txt").strip().splitlines()
    base = words(lines.pop(0).split()[1]) if lines[0].startswith("@base ") else {}
    own = dict(line.split(": ", 1) for line in lines)
    assert len(own) == len(lines), f"{code}: a key is there twice"
    return {**base, **own}


def label(name, code):
    text = json.loads(LABELS[name][CODES.index(code)])
    return html.escape(re.sub(r"\s*\(\{on\}/\{n\}\)", "", text), quote=False)


assert list(NAMES) == CODES, f"the manager's languages are {CODES}"
assert sorted(CODES) == sorted(f[:-4] for f in os.listdir(os.path.join(HERE, "lang"))), "lang/ needs one file for each language"
WORDS = {code: words(code) for code in CODES}


def tokens(text):
    return sorted(re.findall(r"\{(\w+)\}|(</?\w+)", text))


for code, w in WORDS.items():
    en = WORDS["en"]
    assert w.keys() == en.keys(), f"{code}: missing {sorted(en.keys() - w.keys())}, unknown {sorted(w.keys() - en.keys())}"
    for key in en:
        assert tokens(w[key]) == tokens(en[key]), f"{code}: {key} has other labels or tags than the English"


def page(code):
    used = set()

    def t(key):
        used.add(key)
        text = re.sub(r"\{(\w+)\}", lambda m: f'href="{LINKS[m[1]]}"' if m[1] in LINKS else f"<b>{label(m[1], code)}</b>", WORDS[code][key])
        # French puts a space before these marks. It must not wrap, or the mark starts a line alone.
        return re.sub(r" (?=[:;!?])", "\u00a0", text) if code.startswith("fr") else text

    def plain(key):
        return html.escape(html.unescape(re.sub(r"<[^>]+>", "", t(key))))

    def ui(name):
        return f"<b>{label(name, code)}</b>"

    root = "" if code == "en" else "../"

    def p(key, cls=""):
        return f'<p class="{cls}">{t(key)}</p>' if cls else f"<p>{t(key)}</p>"

    def h(key, anchor=""):
        return f'<h3 id="{anchor}">{t(key)}</h3>' if anchor else f"<h3>{t(key)}</h3>"

    def say(pose, *keys):
        """Pointing poses stand left of the words; presenting poses stand right, with the open hand towards them."""
        side = " right" if pose.startswith("show") else ""
        return f'<div class="say{side}"><i class="p {pose}"></i><div><b>{t("rank")}</b>{"".join(p(k) for k in keys)}</div></div>'

    def shot(name, size, cap, cls="", pins=()):
        marks = "".join(f'<span class="pin" style="left:{x}%;top:{y}%">{n}</span>' for n, (x, y) in enumerate(pins, 1))
        return (f'<figure class="{cls}"><div class="pic"><img src="{root}img/{name}.webp" width="{size[0]}" height="{size[1]}" alt="{plain(cap)}" loading="lazy">'
                f"{marks}</div><figcaption>{t(cap)}</figcaption></figure>")

    def steps(*keys, cls=""):
        return f'<ol class="{cls}">' + "".join(f"<li><div>{t(k)}</div></li>" for k in keys) + "</ol>"

    def table(head, *rows):
        names = [plain(k) for k in head]
        body = "".join("<tr>" + "".join(f'<td data-l="{names[i]}">{c}</td>' for i, c in enumerate(row)) + "</tr>" for row in rows)
        return f'<table><thead><tr>{"".join(f"<th>{t(k)}</th>" for k in head)}</tr></thead><tbody>{body}</tbody></table>'

    def keys(*names):
        return "+".join(f"<kbd>{n}</kbd>" for n in names)

    tour = [(61.9, 2.6), (72.3, 2.6), (91.7, 2.6), (45.5, 8.1), (21, 15.6), (15, 38.7), (8, 61.3), (81, 7.3), (82.5, 17.1), (75.5, 36.5), (27, 97.4)]
    sections = [
        ("quick", "h_quick", steps("q1", "q2", "q3", "q4", "q5", "q6") + shot("no-game", (900, 190), "c_nogame") + p("p_first", "tip")
         + shot("game-mods", (1420, 655), "g_mods")
         + say("point-serious", "s_first1", "s_first2")
         + h("h_warn") + p("p_warn") + "<pre><code>(Get-FileHash ndiv_mod_manager.exe).Hash</code></pre>"
         + h("h_crash") + p("p_crash") + shot("crash-reports", (525, 270), "c_crash", "small") + p("p_crash_data")),
        ("window", "h_window", shot("window", (1600, 1000), "c_window", pins=tour) + steps(*(f"w{n}" for n in range(1, 12)), cls="legend")
         + say("show", "s_win1", "s_win2") + p("p_win")),
        ("mods", "h_mods", h("h_add") + p("p_add1") + p("p_add2") + h("h_several") + p("p_several")
         + h("h_needs", "needs") + p("p_needs") + shot("needs", (1280, 800), "c_needs") + say("point-happy", "s_needs1", "s_needs2")
         + h("h_conf", "conflicts") + p("p_conf1") + shot("conflict", (1280, 480), "c_conf") + p("p_conf2") + say("point-serious", "s_conf1", "s_conf2")
         + h("h_ver", "versions") + p("p_ver1") + shot("versions", (988, 220), "c_ver") + p("p_ver2", "tip")
         + h("h_fold", "folders") + p("p_fold1") + p("p_fold2") + say("show-happy", "s_fold1", "s_fold2")),
        ("profiles", "h_prof", p("p_prof1")
         + table(("th_button", "th_does"), (ui("new"), t("pr1")), (ui("rename_more"), t("pr2")), (ui("delete_more"), t("pr3")))
         + p("p_prof2") + say("point", "s_prof1", "s_prof2")),
        ("code", "h_code", p("p_code1") + p("p_code2", "warn") + say("show-serious", "s_code1", "s_code2") + steps("k1", "k2", "k3", "k4")
         + shot("code", (480, 210), "c_code", "small") + p("p_code3") + h("h_badges")
         + table(("th_badge", "th_means", "th_do"), *((ui(b), t(f"b{n}a"), t(f"b{n}b")) for n, b in enumerate(
             ("badge_changed", "badge_clash", "badge_built_in", "badge_replaces", "badge_off"), 1)))
         + say("point-flustered", "s_chg")),
        ("pilots", "h_pil", steps("i1", "i2", "i3") + shot("pilots", (1280, 298), "c_pil") + shot("game-pilots", (1420, 655), "g_pilots") + p("p_pil")
         + table(("th_part", "th_is"), *((ui(b), t(f"pt{n}")) for n, b in enumerate(("model_row", "background", "fighting_style", "save"), 1)))
         + say("show-happy", "s_pil1", "s_pil2") + p("p_sheet") + p("p_newmodel")),
        ("files", "h_files", p("p_files1") + shot("user-files", (1280, 290), "c_files")
         + table(("th_drop", "th_becomes", "th_then"), ("<code>.po</code>", t("f1"), "SETTINGS &gt; GAMEPLAY &gt; LANGUAGE"),
                 ("<code>.mp3</code> <code>.ogg</code> <code>.wav</code>", t("f2"), t("f2g")), ("<code>.png</code> <code>.jpg</code>", t("f3"), t("f3g")))
         + shot("game-language", (470, 130), "g_language", "small") + shot("game-music", (940, 370), "g_music") + shot("game-decals", (1600, 900), "g_decals")
         + p("p_files2") + say("point-happy", "s_file1", "s_file2")),
        ("multi", "h_multi", p("p_multi1") + shot("multiplayer", (1400, 465), "c_multi") + steps("m1", "m2", "m3") + p("p_multi2")
         + say("show-serious", "s_multi1", "s_multi2")),
        ("editor", "h_edit", p("p_edit") + steps("e1", "e2", "e3", "e4") + say("point-flustered", "s_edit") + shot("editor", (1500, 938), "c_edit")
         + p("p_bal") + p("p_prev") + shot("preview", (1500, 938), "c_prev") + say("show-flustered", "s_ten1", "s_ten2")
         + h("h_patch", "patch") + p("p_patch") + f'<div class="two">{steps("a1", "a2", "a3", "a4")}{shot("add-menu", (412, 288), "c_add")}</div>'
         + h("h_undo") + table(("th_use", "th_to"), (f'{keys("Ctrl", "Z")}, {keys("Ctrl", "Y")}', t("u1")),
                               *((ui(b), t(f"u{n}")) for n, b in enumerate(("discard", "reset", "restore", "overwrite_defaults"), 2)))
         + p("p_upd", "tip") + p("p_ref", "dim")),
        ("data", "h_data", p("p_data") + shot("your-data", (550, 182), "c_data", "small") + h("h_back", "backup") + p("p_back")
         + say("show", "s_back1", "s_back2") + h("h_del", "delete") + p("p_del", "warn") + say("point-serious", "s_del") + h("h_rem", "remove") + p("p_rem")
         + table(("th_level", "th_goes", "th_stays"), (ui("delete_level_game"), t("r1a"), t("r1b")), (ui("delete_level_all"), t("r2a"), t("r2b")))),
        ("trouble", "h_trou", say("point", "s_trou")
         + table(("th_see", "th_do"), (t("t1a"), t("t1b")), (ui("game_folder_not_found"), t("t2b")), (ui("launch_running"), t("t3b")), (t("t4a"), t("t4b")),
                 (ui("badge_needs"), t("t5b")), (ui("badge_conflict"), t("t6b")), *((t(f"t{n}a"), t(f"t{n}b")) for n in range(7, 12)))
         + p("p_log") + h("h_keys", "keys")
         + table(("th_key", "th_does"), (keys("Ctrl", "F"), t("y1")), (keys("Ctrl", "A"), t("y2")), (keys("Delete"), t("y3")), (t("y4k"), t("y4")),
                 (f'{keys("Ctrl", "Z")}, {keys("Ctrl", "Y")}', t("y5")))
         + say("show-happy", "s_end1", "s_end2")),
    ]
    # Paper labels that somebody stuck on the top picture, and Shiori's notes about them. guide.css keeps them off her face.
    stickers = (f'<b class="st a">{t("st_easy")}</b><span class="sg"><b class="st b">{t("st_five")}</b><i class="sn a">{t("sn_time")}</i></span>'
                f'<b class="st c">{t("st_noexp")}</b><b class="st d">{t("st_dummies")}</b><i class="sn b">{t("sn_mine")}</i>')
    themes = "".join(f'<option value="{v}">{plain("theme_" + (v.replace("-", "_") or "default"))}</option>' for v in THEMES)
    langs = "".join(f'<option value="{c}" lang="{c}"{" selected" if c == code else ""}>{n}</option>' for c, n in NAMES.items())
    # The newest version is at the top of the site, each older one in a folder below it.
    top = root + ("" if VERSION == VERSIONS[0] else "../")
    latest = f" ({plain('latest')})"
    versions = "".join(f'<option value="{top}{"" if i == 0 else v + "/"}"{" selected" if v == VERSION else ""}>v{v}{latest if i == 0 else ""}</option>'
                       for i, v in enumerate(VERSIONS))
    alternates = "".join(f'<link rel="alternate" hreflang="{c}" href="{root}{"" if c == "en" else c + "/"}">' for c in CODES)
    result = f'''<!DOCTYPE html>
<html lang="{code}"><head><meta charset="utf-8"><title>{plain("title")}</title>
<meta name="viewport" content="width=device-width, initial-scale=1"><meta name="description" content="{plain("desc")}">{alternates}
<script src="{root}start.js" data-codes="{" ".join(CODES)}"></script>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Barlow+Condensed:wght@600;700&family=Barlow:wght@400;600;700&family=Caveat:wght@600&display=swap">
<link rel="stylesheet" href="{root}guide.css"></head><body><div class="picks"><label>{t("theme")} <select id="palette">{themes}</select></label><select id="lang" aria-label="{plain("language")}">{langs}</select><select id="version" aria-label="{plain("version")}">{versions}</select></div>
<main>
<header><div><h1>{t("title")}</h1>{p("lede")}</div><div class="hero"><img src="{root}img/hero.webp" width="500" height="625" alt="{plain("alt_hero")}">{stickers}</div></header>
{say("point", "s_hi1", "s_hi2")}
{"".join(f'<section><h2 id="{i}">{t(k)}</h2>{b}</section>' for i, k, b in sections)}
<div class="bonus"><img src="{root}img/bonus.webp" width="275" height="1100" alt="{plain("alt_bonus")}" loading="lazy">
<div class="say"><div><b>{t("rank")}</b>{p("x1")}{p("x2")}{p("x3")}</div></div></div>
</main><nav id="jump" aria-label="{plain("sections")}"><button aria-expanded="false">{t("sections")}</button><div>{"".join(f'<a href="#{i}">{t(k)}</a>' for i, k, _ in sections)}</div></nav>
<script src="{root}guide.js"></script></body></html>
'''
    assert used == WORDS[code].keys(), f"never shown: {WORDS[code].keys() - used}"
    return result


out = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "target", "user-guide"))
for code in CODES:
    folder = out if code == "en" else os.path.join(out, code)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "index.html"), "w", encoding="utf8", newline="\n") as f:
        f.write(page(code))
for name in ("guide.css", "guide.js", "start.js"):
    shutil.copy(os.path.join(HERE, name), out)
shutil.copytree(os.path.join(HERE, "img"), os.path.join(out, "img"), dirs_exist_ok=True)
print(f"{len(CODES)} languages in {out}")
