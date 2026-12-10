
(function () {
  const q = document.getElementById("q");
  const results = document.getElementById("results");
  const list = document.getElementById("result-list");
  if (!q || !results || !list) return;
  let index = [];
  const indexUrl = q.getAttribute("data-index") || "search-index.json";
  const base = indexUrl.replace(/search-index\.json$/, "");
  fetch(indexUrl).then(r => r.json()).then(data => { index = data; }).catch(() => {});
  function run() {
    const term = (q.value || "").trim().toLowerCase();
    if (term.length < 2) {
      results.classList.remove("visible");
      list.innerHTML = "";
      return;
    }
    const hits = index.filter(page =>
      page.title.toLowerCase().includes(term) ||
      page.headings.some(h => h.toLowerCase().includes(term)) ||
      page.body.toLowerCase().includes(term)
    ).slice(0, 24);
    results.classList.add("visible");
    if (!hits.length) {
      list.innerHTML = "<li class=\"miss\">No matches</li>";
      return;
    }
    list.innerHTML = hits.map(h => {
      const snip = (h.headings.find(x => x.toLowerCase().includes(term)) || h.title);
      return "<li><a href=\"" + base + h.file + "\"><strong>" + escapeHtml(h.title) + "</strong></a> — " + escapeHtml(snip) + "</li>";
    }).join("");
  }
  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;","\"":"&quot;","'":"&#39;"}[c]));
  }
  q.addEventListener("input", run);
  q.addEventListener("keyup", run);
})();
