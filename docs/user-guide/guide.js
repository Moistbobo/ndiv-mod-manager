{
  const palette = document.getElementById("palette"), lang = document.getElementById("lang");
  const show = () => { paint(); palette.value = store.get("bts-theme"); lang.value = here; };
  show();
  // The back button can bring the page back as it was left.
  addEventListener("pageshow", show);
  palette.addEventListener("change", () => {
    store.set("bts-theme", palette.value);
    if (palette.value) document.documentElement.dataset.palette = palette.value; else delete document.documentElement.dataset.palette;
  });
  lang.addEventListener("change", () => {
    store.set("guide-lang", lang.value.replace(/^(pt|fr)-/, "$1_"));
    // ?lang= makes English stick even where the choice could not be kept.
    location.href = lang.value === "en" ? address("en").replace("index.html", "index.html?lang=en") : address(lang.value);
  });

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
