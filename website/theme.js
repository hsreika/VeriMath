(() => {
  const media = matchMedia("(prefers-color-scheme: dark)");
  function apply() {
    let saved;
    try {
      saved = localStorage.getItem("verimath-theme");
    } catch {}
    document.documentElement.dataset.theme =
      saved || (media.matches ? "dark" : "light");
  }
  apply();
  media.addEventListener("change", apply);
  document.addEventListener("click", (event) => {
    if (!event.target.closest(".theme")) return;
    const theme =
      document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    try {
      localStorage.setItem("verimath-theme", theme);
    } catch {}
    document.documentElement.dataset.theme = theme;
  });
})();
