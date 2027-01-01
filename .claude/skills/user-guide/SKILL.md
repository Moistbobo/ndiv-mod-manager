---
name: user-guide
description: Update, translate, rebuild and check the illustrated user guide in docs/user-guide (the GitHub Pages site with Shiori). Use when the manager's features, buttons, limits or languages change, when a release is being prepared, when a guide screenshot is out of date, or when asked to regenerate the docs or the guide.
---

# User guide

Run everything from the repo root. Building needs Python 3.12 or newer. The check also needs Chrome or Edge.

| File in `docs/user-guide` | What it holds |
|---|---|
| `lang/<code>.txt` | The words, one `key: text` line each. `en.txt` is the source |
| `build.py` | The layout: `sections` says which keys, pictures and Shiori poses go where |
| `build_all.py` | The whole site: this checkout at the top, each older release in its own folder |
| `guide.css`, `guide.js`, `start.js` | Looks, menus, and the choice of language |
| `img/` | Screenshots and Shiori |

Never edit `target/user-guide`. It is the output.

## 1. Find what is out of date

```bash
git log --oneline $(git log -1 --format=%h -- docs/user-guide/lang/en.txt)..HEAD -- src README.md docs ':!docs/user-guide'
```

Read each change a player can notice, and compare it with `en.txt`. Check every fact (limits, file types,
game versions, what a button does) in `src` or the other docs. Don't write one from memory. If only a
label in `src/text.rs` got new words, there is nothing to edit: the build picks them up.

## 2. Change the words

- Write a button or tab as `{name}`, where `name` is its label in `src/text.rs`. Never type its words.
- Write links as `<a {releases}>…</a>`. The names are in `LINKS` in `build.py`.
- Change `en.txt` first, then **the same key in every other file**. The build finds a missing key, label or
  tag. It can't find a translation that still says the old thing, so look for that yourself:
  `git diff --stat docs/user-guide/lang` must list every language.
- `fr-CA.txt` holds only the lines that differ from `fr.txt`. If you change a line in `fr.txt`, check whether
  `fr-CA.txt` has its own.
- To add a key, also put it in `build.py`. To remove one, remove it from both.
- A new language of the manager needs `lang/<code>.txt`, its name in `NAMES`, and a place in
  `fromBrowser` in `start.js`. Fonts for its letters go in `guide.css`.

Write short, plain sentences. Keep the help itself out of Shiori's lines: a reader who skips her must
miss nothing.

### Shiori's lines (`s_*`, `x1` to `x3`)

1st Lt. Shiori Nakazawa gives the guide like a mission briefing. She is shy, formal and careful: "U-um",
"please", trailing "...". She is strict about safety, quietly proud of being prepared, and fond of the
Major, whom she would never admit to watching. Her jokes are dry and she doesn't notice them. Use one or
two short lines at a time. She never invents facts or numbers about the manager.

Poses: `point*` stands left of the words and `show*` stands right. Each has a plain, `-happy`, `-serious`
and `-flustered` form.

### Translations

- Match the manager's form of address in the instructions: German *du*, Spanish *tú*, French *vous*,
  Russian *вы*, Polish *ty*, Greek *εσείς*. Shiori speaks formally, to a group.
- Names stay in Latin letters, except in Chinese and Japanese. Copy the rank, the names and the word for
  the Major from the lines already in that file.
- The game's own menus stay in English in every language: MODS, CUSTOM PILOTS, MY MUSIC, DECALS.
- Canadian French has no space before `:`, `!` and `?`. French has one.

## 3. Change a picture

### Of the game (`game-*.webp`)

```bash
python .claude/skills/user-guide/game_shots.py <game folder> <samples folder>
```

This takes all five in about a minute, on Windows, and needs Pillow. It runs a sandbox copy of the game
with save data of its own, off the screen and without taking the focus, so it is safe while the user works.
The samples folder holds the mods, pilots, decals and songs to show, and the top of the script says how.
Ask the user which ones to show. Look at each picture before you keep it: a new game version can move or
rename a menu, and then `game_shots.gd` needs the change. Keep the captions (`g_*`) true to the pictures.

Never print or copy the player's own `settings.cfg`. It can hold API keys.

### Of the manager

Starting the manager takes the keyboard focus, so ask the user first. Use the English window and a
library with no private names or paths in it. Crop to the part that matters, then save at most 1600
pixels wide:

```bash
python -c "import sys; from PIL import Image; im = Image.open(sys.argv[1]).convert('RGB'); im.thumbnail((1600, 1600)); im.save(sys.argv[2], quality=84, method=6); print(im.size)" new.png docs/user-guide/img/editor.webp
```

Put the printed size in that picture's `shot(...)` in `build.py`. For `window`, also correct `tour`: the
numbered marks, in percent from the left and top, in the order of `w1` to `w11`. A mark must not cover words.

## 4. Build and check

```bash
python .claude/skills/user-guide/check.py
```

This builds the site, opens every language in a real browser at desktop and phone width, and tries each
theme. It fails on a missing picture, a link that leads nowhere, a page wider than the screen, or a header
that covers headings. It also writes screenshots and prints their paths. **Open them and look.** To see a
part you changed, give its section: `check.py --section multi --lang ja`. Check one language with long
words (`de`, `ru`) and one of `ja`, `ko`, `zh-Hans`, `zh-Hant`.

## 5. Publish

Open a pull request. The `user-guide` workflow builds it there, and publishes after the merge to `master`.

Versions need no work. The main address shows `master` under the version in `Cargo.toml`. When that is
raised, the last release's guide moves to `/<version>/`, built from its tag, and is never edited again.
So that this keeps working, `build.py` must go on taking `<output folder> <version>...`, newest first.

In your report, say which languages you translated without a native speaker's check.
