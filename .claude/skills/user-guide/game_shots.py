"""Takes the guide's pictures of the game itself. Windows only. Needs Pillow.

python .claude/skills/user-guide/game_shots.py <game folder> <samples folder> [output folder]

The samples folder holds what the pictures show, in folders named like the game's: mods/*.zip,
custom_pilots/, decals/ and user-dropbox/. The game runs in a sandbox beside the game folder, with save
data of its own, no sound, and a window that stays off the screen and never takes the focus. Neither the
game folder nor the player's save data is written to. The sandbox is deleted afterwards.
"""
import json, os, re, shutil, subprocess, sys, tempfile, zipfile
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
IMG = os.path.join(HERE, "..", "..", "..", "docs", "user-guide", "img")
# What to keep of each 1600 x 900 picture.
CROPS = {"game-mods": (90, 170, 1510, 825), "game-pilots": (90, 170, 1510, 825), "game-language": (560, 12, 1030, 142),
         "game-decals": (0, 0, 1600, 900), "game-music": (330, 270, 1270, 640)}
PILOT = {"alive": True, "name": "Nakazawa", "callsign": "SHIORI", "class": "PILOT", "rank": "1ST LT.", "id": "1-1", "look": {}, "tsf": {}}


def mod_id(path):
    with zipfile.ZipFile(path) as z:
        name = min((n for n in z.namelist() if n.split("/")[-1] == "mod.json"), key=len)
        return json.loads(z.read(name).decode("utf-8-sig"))["id"]


def main():
    game, samples = map(os.path.abspath, sys.argv[1:3])
    to = os.path.abspath(sys.argv[3] if len(sys.argv) > 3 else IMG)
    mods = [mod_id(os.path.join(samples, "mods", f)) for f in sorted(os.listdir(os.path.join(samples, "mods"))) if f.endswith(".zip")]
    on = max(1, len(mods) // 2)  # the mod after these is ticked in the picture
    # Beside the game, because a hard link can't reach another drive.
    with tempfile.TemporaryDirectory(prefix="guide-shots-", dir=os.path.dirname(game), ignore_cleanup_errors=True) as box:
        play, shots = os.path.join(box, "game"), os.path.join(box, "shots")
        shutil.copytree(samples, play)
        os.mkdir(shots)
        for name in os.listdir(game):
            if name == "NDIV.exe" or name.endswith((".pck", ".dll")):
                os.link(os.path.join(game, name), os.path.join(play, name))
        script = os.path.join(HERE, "game_shots.gd").replace("\\", "/")
        with open(os.path.join(play, "override.cfg"), "w") as f:
            f.write(f'[autoload]\n\nShots="*{script}"\n\n[display]\n\nwindow/size/no_focus=true\nwindow/size/mode=0\n')
        runs = []
        for run, options in (("menu", []), ("sortie", ["--", "--debug-scene=empty_field", "--mods=" + mods[0]])):
            appdata = os.path.join(box, run)
            user = os.path.join(appdata, "Godot", "app_userdata", "NDIV")
            os.makedirs(user)
            with open(os.path.join(user, "pilot.json"), "w") as f:
                json.dump(PILOT, f)
            with open(os.path.join(user, "settings.cfg"), "w") as f:
                f.write(f'[mods]\n\nenabled={json.dumps(mods[:on])}\norder={json.dumps(mods)}\n\n[display]\n\nlanguage="en"\n')
            env = {**os.environ, "APPDATA": appdata, "GUIDE_RUN": run, "GUIDE_OUT": shots, "GUIDE_TICK": mods[min(on, len(mods) - 1)]}
            log = open(os.path.join(box, run + ".txt"), "w")
            runs.append((run, log, subprocess.Popen([os.path.join(play, "NDIV.exe"), "--resolution", "1600x900", "--audio-driver", "Dummy", *options],
                                                    cwd=play, env=env, stdout=log, stderr=log)))
        for run, log, process in runs:
            try:
                process.wait(110)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
            log.close()
        for name, crop in CROPS.items():
            shot = os.path.join(shots, name + ".png")
            if not os.path.exists(shot):
                for run, log, _ in runs:
                    with open(log.name, encoding="utf8", errors="replace") as f:
                        print(f"--- {run}", *re.findall(r"(?m)^(?:SCRIPT )?ERROR.*\n.*", f.read())[-5:], sep="\n")
                sys.exit(f"{name} was not taken")
            picture = Image.open(shot).convert("RGB").crop(crop)
            picture.save(os.path.join(to, name + ".webp"), quality=84, method=6)
            print(name, picture.size)


main()
