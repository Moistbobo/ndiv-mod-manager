"""Builds the whole site:  python docs/user-guide/build_all.py [output folder]

The guide of this checkout goes to the top of the site. Each older release whose tag holds a guide
goes to a folder named after its version. It is built by its own build.py, so it stays as it was
released; only the version menu knows of newer ones. Needs the git tags.
"""
import io, os, re, shutil, subprocess, sys, tarfile, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
PARTS = ["docs/user-guide", "src/text.rs", "Cargo.toml"]


def git(*args):
    return subprocess.run(["git", "-C", REPO, *args], check=True, capture_output=True).stdout


def number(version):
    return tuple(map(int, version.split(".")))


with open(os.path.join(REPO, "Cargo.toml"), encoding="utf8") as f:
    newest = re.search(r'(?m)^version = "(.+?)"', f.read())[1]
tags = re.findall(r"(?m)^v(\d+\.\d+\.\d+)$", git("tag").decode())
older = [v for v in sorted(tags, key=number, reverse=True)
         if number(v) < number(newest) and git("ls-tree", "--name-only", "v" + v, "docs/user-guide/build.py")]

out = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "target", "user-guide"))
shutil.rmtree(out, ignore_errors=True)


def build(folder, to):
    subprocess.run([sys.executable, os.path.join(folder, "docs", "user-guide", "build.py"), to, newest, *older], check=True)


build(REPO, out)
for version in older:
    with tempfile.TemporaryDirectory() as folder:
        tarfile.open(fileobj=io.BytesIO(git("archive", "v" + version, *PARTS))).extractall(folder, filter="data")
        build(folder, os.path.join(out, version))
print("versions:", newest, *older)
