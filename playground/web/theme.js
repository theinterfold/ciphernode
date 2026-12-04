// Pick the theme before the first paint: the reader's choice, otherwise the system's. The
// explorer keeps the same choice under the same key.
{
  let chosen = null;
  try {
    chosen = localStorage.getItem("explorer-theme");
  } catch {}
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  document.documentElement.dataset.theme = chosen ?? (dark ? "dark" : "light");
}
