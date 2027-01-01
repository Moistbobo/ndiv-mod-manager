// Runs before the page is drawn. The theme and language are kept under the names that the mission
// guides use, and both sites share an address, so a choice made on one holds on the other.
const store = {
  get(key) { try { return localStorage.getItem(key) || ""; } catch { return ""; } },
  set(key, value) { try { localStorage.setItem(key, value); } catch { /* not kept */ } },
};
const here = document.documentElement.lang;
const codes = document.currentScript.dataset.codes.split(" ");
// The mission guides write pt_BR where the manager writes pt-BR.
const known = code => codes.find(c => c === code.replace("_", "-"));
const root = new URL(here === "en" ? "./" : "../", location.href);
const address = code => new URL((code === "en" ? "" : code + "/") + "index.html" + location.hash, root).href;

// The same rules as Lang::from_locale in src/text.rs.
function fromBrowser(tag) {
  const parts = tag.toLowerCase().split(/[-_]/), has = part => parts.includes(part);
  if (parts[0] === "zh") return !has("hans") && ["hant", "tw", "hk", "mo"].some(has) ? "zh-Hant" : "zh-Hans";
  if (parts[0] === "fr") return has("ca") ? "fr-CA" : "fr";
  return parts[0] === "pt" ? "pt-BR" : known(parts[0]) || "en";
}

// Only the plain address picks a language by itself. A link to one language stays in it.
if (here === "en") {
  const asked = known(new URLSearchParams(location.search).get("lang") || "");
  const want = asked || known(store.get("guide-lang")) || fromBrowser(navigator.language || "en");
  if (want !== "en") location.replace(address(want));
}

function paint() {
  const theme = store.get("bts-theme");
  if (theme) document.documentElement.dataset.palette = theme; else delete document.documentElement.dataset.palette;
}
paint();
