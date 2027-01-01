"""Builds the user guide and checks it in a real browser.

python .claude/skills/user-guide/check.py [--section id] [--lang code] [--shots folder]
"""
import argparse, glob, json, os, re, shutil, subprocess, sys, tempfile, threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
BROWSERS = [r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "google-chrome", "chromium", "chromium-browser", "msedge"]
# Runs in the browser, on a page that holds the guide in a frame, and sends back what is wrong.
SCRIPT = r"""
const f = document.querySelector("iframe"), wrong = [], wait = ms => new Promise(r => setTimeout(r, ms));
const load = url => new Promise(r => { f.onload = () => r(); f.src = url; });
(async () => {
  for (const url of PAGES) {
    await load(url); await wait(150);
    const d = f.contentDocument, w0 = f.contentWindow, root = d.documentElement, bar = d.querySelector(".picks"), say = what => wrong.push(`${url}: ${what}`);
    const pictures = [...d.images]; pictures.forEach(i => i.loading = "eager");
    await Promise.all(pictures.map(i => i.complete || new Promise(r => { i.onload = i.onerror = r; })));
    for (const src of new Set(pictures.filter(i => !i.naturalWidth).map(i => i.src))) {
      // Once more, because a busy computer can drop a request.
      const again = new Image(); again.src = src + "?again";
      await new Promise(r => { again.onload = again.onerror = r; });
      if (!again.naturalWidth) say(`${src.split("/").pop()} does not load`);
    }
    root.style.scrollBehavior = "auto";
    for (const width of [1200, 760, 360]) {
      f.style.width = width + "px"; await wait(50);
      w0.scrollTo(0, 0);
      const hero = d.querySelector(".hero img").getBoundingClientRect(), edge = d.querySelector("header").getBoundingClientRect();
      const head = { left: hero.left + hero.width * 0.33, right: hero.left + hero.width * 0.69, top: hero.top + hero.height * 0.03, bottom: hero.top + hero.height * 0.36 };
      for (const label of d.querySelectorAll(".hero :is(.st, .sn)")) {
        const r = label.getBoundingClientRect();
        if (!r.width) continue;
        if (r.left < head.right && r.right > head.left && r.top < head.bottom && r.bottom > head.top) say(`"${label.textContent}" covers Shiori's face at ${width} px`);
        if (r.top < edge.top - 4 || r.bottom > edge.bottom + 4) say(`"${label.textContent}" hangs out of the top of the page at ${width} px`);
      }
      if (root.scrollWidth > root.clientWidth) say(`wider than the screen at ${width} px`);
      if (bar.scrollWidth > bar.clientWidth) say(`the menus do not fit at ${width} px`);
      d.querySelectorAll("h2[id]")[2].scrollIntoView(); await wait(30);
      if (bar.getBoundingClientRect().top !== 0) say(`the menus do not stay at the top at ${width} px`);
      if (d.querySelectorAll("h2[id]")[2].getBoundingClientRect().top < bar.offsetHeight) say(`the menus cover a heading at ${width} px`);
    }
    if (url === PAGES[0]) {
      const themes = d.getElementById("palette"), seen = new Set();
      for (const option of themes.options) {
        themes.value = option.value; themes.dispatchEvent(new Event("change"));
        seen.add(f.contentWindow.getComputedStyle(d.body).backgroundColor);
      }
      if (seen.size !== themes.options.length) say("two themes have the same background, or one is missing from guide.css");
      // Another language comes into the open page: nothing loads again, and the reader stays where they were.
      const w = f.contentWindow, pick = d.getElementById("lang"), piece = d.querySelectorAll("main h3")[9];
      const fetched = async url => new DOMParser().parseFromString(await (await fetch(url)).text(), "text/html");
      // The words and not the markup, because the page marks the section that the reader is in.
      const same = (part, page) => d.querySelector(part).textContent === page.querySelector(part).textContent;
      const to = async code => {
        pick.value = code; pick.dispatchEvent(new Event("change"));
        for (let i = 0; i < 100 && root.lang !== code; i++) await wait(20);
        await wait(50);
      };
      f.style.width = "1200px"; w.kept = true; piece.scrollIntoView(); await wait(50);
      const top = piece.getBoundingClientRect().top;
      await to("ja");
      if (!w.kept) say("changing the language loaded the page again");
      else {
        const ja = await fetched("ja/index.html");
        if (d.querySelector("main").innerHTML !== ja.querySelector("main").innerHTML || !same(".picks", ja) || !same("#jump", ja) || d.title !== ja.title) say("changing the language left words of the old one");
        if (!w.location.pathname.endsWith("/ja/index.html")) say("changing the language did not change the address");
        if (Math.abs(piece.getBoundingClientRect().top - top) > 2) say("changing the language moved the reader");
        if ([...d.images].some(i => i.complete && !i.naturalWidth)) say("changing the language broke a picture");
        await to("en");
        if (!same("main", await fetched("index.html")) || pick.value !== "en") say("changing the language back did not bring English back");
      }
      localStorage.clear();
    }
  }
})().catch(e => wrong.push(String(e))).then(() => fetch("/done", { method: "POST", body: JSON.stringify(wrong) }));
"""


def dead_links(site):
    for file in glob.glob(site + "/**/index.html", recursive=True):
        with open(file, encoding="utf8") as f:
            page = f.read()
        ids = set(re.findall(r'\bid="([^"]+)"', page))
        for link in set(re.findall(r'(?:href|src)="([^"]+)"', page)):
            if link.startswith("#"):
                good = link[1:] in ids
            else:
                good = link.startswith("mailto:") or "://" in link or os.path.exists(os.path.join(os.path.dirname(file), link))
            if not good:
                yield f"{os.path.relpath(file, site)}: {link} leads nowhere"


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # a problem can quote words in any language
    args = argparse.ArgumentParser()
    args.add_argument("--section", default="")
    args.add_argument("--lang", default="en")
    args.add_argument("--shots", default=os.path.join(REPO, "target", "user-guide-shots"))
    args = args.parse_args()
    browser = next((b for b in map(shutil.which, BROWSERS) if b), None) or sys.exit("needs Chrome or Edge")

    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp:
        site, reply, done = os.path.join(temp, "site"), [], threading.Event()
        subprocess.run([sys.executable, os.path.join(REPO, "docs", "user-guide", "build_all.py"), site], check=True)
        codes = re.search(r'data-codes="([^"]+)"', open(os.path.join(site, "index.html"), encoding="utf8").read())[1].split()
        if args.lang not in codes:
            sys.exit(f"--lang is one of {' '.join(codes)}")
        pages = ["index.html?lang=en"] + [c + "/index.html" for c in codes if c != "en"]

        class Handler(SimpleHTTPRequestHandler):
            def __init__(self, *a):
                super().__init__(*a, directory=site)

            def log_message(self, *a):
                pass

            def do_POST(self):
                reply.extend(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
                self.send_response(204)
                self.end_headers()
                done.set()

        ThreadingHTTPServer.request_queue_size = 128  # the default of 5 drops pictures
        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        home = f"http://127.0.0.1:{server.server_port}/"

        def start(name, *options):
            return subprocess.Popen([browser, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run",
                                     "--user-data-dir=" + os.path.join(temp, name), *options], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        def frame(name, body):
            with open(os.path.join(site, name), "w", encoding="utf8") as f:
                f.write('<!DOCTYPE html><meta charset="utf-8"><body style="margin:0">' + body)

        frame("check.html", f'<iframe style="width:1200px;height:900px"></iframe><script>const PAGES = {json.dumps(pages)};{SCRIPT}</script>')
        run = start("check", "--remote-debugging-port=0", home + "check.html")
        if not done.wait(90):
            reply.append("the browser did not finish in 90 seconds")
        run.terminate()
        run.wait()
        wrong = [*dead_links(site), *reply]

        os.makedirs(args.shots, exist_ok=True)
        page = pages[codes.index(args.lang)]
        for name, width, height in (("desktop", 1200, 1600), ("phone", 390, 1600)):
            # A frame, because a headless window can't be as narrow as a phone.
            frame(name + ".html", f'<iframe style="width:{width}px;height:{height}px;border:0" src="{page}"></iframe><script>'
                  f'const f = document.querySelector("iframe"), at = {json.dumps(args.section)};'
                  'f.onload = () => { const d = f.contentDocument; d.documentElement.style.scrollBehavior = "auto";'
                  '[...d.images].forEach(i => i.loading = "eager"); if (at) d.getElementById(at).scrollIntoView(); }</script>')
            shot = os.path.join(args.shots, f"{args.lang}-{args.section or 'top'}-{name}.png")
            start(name, f"--window-size={max(width, 500)},{height}", "--virtual-time-budget=4000", "--screenshot=" + shot, home + name + ".html").wait(60)
            print(shot)
        server.shutdown()
    for line in wrong:
        print(line)
    if wrong:
        sys.exit(f"{len(wrong)} problems")
    print(f"{len(pages)} languages are good")


main()
