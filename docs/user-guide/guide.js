{
  const palette = document.getElementById("palette"), lang = document.getElementById("lang"), version = document.getElementById("version");
  let current = version.value;
  const show = () => { paint(); palette.value = store.get("bts-theme"); lang.value = here; version.value = current; };
  show();
  // The back button can bring the page back as it was left.
  addEventListener("pageshow", show);
  palette.addEventListener("change", () => {
    store.set("bts-theme", palette.value);
    if (palette.value) document.documentElement.dataset.palette = palette.value; else delete document.documentElement.dataset.palette;
  });

  // Where the reader is: the first piece of the page below the menus, and how far down the screen it starts.
  const bar = document.querySelector(".picks"), pieces = () => [...document.querySelectorAll("main :is(h1, h2, h3, p, li, tr, figure)")];
  const place = () => {
    const list = pieces(), i = list.findIndex(piece => piece.getBoundingClientRect().bottom > bar.offsetHeight);
    return i < 0 ? null : [i, list[i].getBoundingClientRect().top];
  };
  const goTo = at => {
    const piece = at && pieces()[at[0]];
    if (piece) scrollBy({ top: piece.getBoundingClientRect().top - at[1], behavior: "instant" });
  };
  // A page that had to load again for its language goes back to the reader's place.
  try {
    const at = JSON.parse(sessionStorage.getItem("guide-at"));
    sessionStorage.removeItem("guide-at");
    if (at) { goTo(at); addEventListener("load", () => goTo(at), { once: true }); }
  } catch { /* starts at the top */ }

  // Makes a part of this page the same as that part of another language's page. Every page has the same
  // parts, so only words and addresses change: nothing is drawn again, and the pictures stay.
  const copy = (mine, theirs) => {
    for (const a of [...mine.attributes]) if (!theirs.hasAttribute(a.name)) mine.removeAttribute(a.name);
    for (const a of theirs.attributes) if (mine.getAttribute(a.name) !== a.value) mine.setAttribute(a.name, a.value);
    const a = [...mine.childNodes], b = [...theirs.childNodes];
    if (a.length !== b.length || a.some((node, i) => node.nodeName !== b[i].nodeName)) mine.innerHTML = theirs.innerHTML;
    else a.forEach((node, i) => { if (node.nodeType === 1) copy(node, b[i]); else if (node.nodeValue !== b[i].nodeValue) node.nodeValue = b[i].nodeValue; });
  };
  let asked = 0;
  lang.addEventListener("change", async () => {
    const code = lang.value, at = place(), turn = ++asked;
    store.set("guide-lang", code.replace(/^(pt|fr)-/, "$1_"));
    // ?lang= makes English stick even where the choice could not be kept.
    const url = code === "en" ? address("en").replace("index.html", "index.html?lang=en") : address(code);
    try {
      const reply = await fetch(url.split("#")[0]);
      const page = new DOMParser().parseFromString(await reply.text(), "text/html");
      if (turn !== asked) return;
      if (!reply.ok || page.documentElement.lang !== code) throw new Error("not the guide");
      // First, because the addresses in the new words start from the new address.
      history.replaceState(null, "", url);
      document.documentElement.lang = here = code;
      document.title = page.title;
      const head = 'meta[name="description"], link[rel="alternate"]', theirs = page.querySelectorAll(head);
      document.querySelectorAll(head).forEach((part, i) => copy(part, theirs[i]));
      current = page.getElementById("version").value;
      copy(document.body, page.body);
      show();
      goTo(at);
      mark();
    } catch {
      // A page opened from a file can't fetch, so it loads the other page.
      try { sessionStorage.setItem("guide-at", JSON.stringify(at)); } catch { /* starts at the top */ }
      location.href = url;
    }
  });

  // ?lang= and not the folder, because an older version can lack a language.
  version.addEventListener("change", () => { location.href = `${version.value}index.html?lang=${here}${location.hash}`; });

  const jump = document.getElementById("jump"), button = jump.querySelector("button"), links = [...jump.querySelectorAll("a")];
  const parts = links.map(a => document.getElementById(a.hash.slice(1)));
  const open = on => { jump.classList.toggle("open", on); button.setAttribute("aria-expanded", on); };
  button.addEventListener("click", () => open(!jump.classList.contains("open")));
  jump.addEventListener("click", e => { if (e.target.closest("a")) open(false); });
  const mark = () => {
    let now = -1;
    parts.forEach((part, i) => { if (part.getBoundingClientRect().top < innerHeight * 0.35) now = i; });
    if (innerHeight + scrollY >= document.body.scrollHeight - 4) now = parts.length - 1;
    links.forEach((a, i) => i === now ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current"));
  };
  addEventListener("scroll", mark, { passive: true });
  addEventListener("resize", mark);
  mark();
}
