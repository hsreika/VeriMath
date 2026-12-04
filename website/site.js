const search = document.querySelector("#search");
const results = document.querySelector("#hits");
const base = document.body.dataset.base;
let index;
async function findDocs() {
  const query = search.value.trim().toLowerCase();
  results.replaceChildren();
  results.hidden = !query;
  const status = document.querySelector("#search-status");
  status.textContent = "";
  if (!query) return;
  try {
    index ??= fetch(base + "search.json").then((response) => {
      if (!response.ok) throw new Error("search index");
      return response.json();
    });
    const words = query.split(/\s+/);
    const hits = (await index)
      .map((doc) => {
        const name = doc.title.toLowerCase();
        const score = words.every((w) => doc.text.includes(w))
          ? 1 + words.filter((w) => name.includes(w)).length * 3
          : 0;
        return { doc, score };
      })
      .filter((hit) => hit.score)
      .sort((a, b) => b.score - a.score)
      .slice(0, 7);
    if (search.value.trim().toLowerCase() !== query) return;
    results.replaceChildren();
    for (const { doc } of hits) {
      const link = document.createElement("a");
      link.href = base + doc.url;
      link.textContent = doc.title;
      const item = document.createElement("li");
      item.append(link);
      results.append(item);
    }
    status.textContent = hits.length ? hits.length + " results. Use Tab to follow a link." : "No matching documentation.";
    if (!hits.length) results.textContent = status.textContent;
  } catch {
    index = undefined;
    if (search.value.trim().toLowerCase() !== query) return;
    status.textContent = "Search is unavailable.";
    results.textContent = "Search is unavailable. Use the guide links below.";
  }
}
search.addEventListener("input", findDocs);
search.addEventListener("keydown", (event) => {
  if (event.key === "ArrowDown") results.querySelector("a")?.focus();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !results.hidden) {
    search.value = "";
    results.hidden = true;
    search.focus();
  }
});
document.addEventListener("focusin", (event) => {
  if (!event.target.closest(".search")) results.hidden = true;
});
const demo = document.querySelector("#demo");
if (demo) {
  const output = demo.querySelector("output");
  try {
    const engine = await import("./engine/verimath.js");
    await engine.default();
    function grade() {
      const result = engine.verify(
        demo.querySelector("#key").value,
        demo.querySelector("#answer").value,
      );
      const label =
        result.equivalent === true
          ? "Equivalent"
          : result.equivalent === false
            ? "Different"
            : "Needs review";
      output.textContent = label + " · " + result.message;
    }
    demo.addEventListener("submit", (event) => {
      event.preventDefault();
      grade();
    });
    demo.addEventListener("input", () => {
      output.textContent = "Ready to check";
    });
    demo.querySelector("button").disabled = false;
    grade();
  } catch {
    output.textContent =
      "The WebAssembly grader could not load. Reload the page to try again.";
  }
}
