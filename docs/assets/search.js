(() => {
  const overlay = document.getElementById("overlay");
  const overlayInput = document.getElementById("overlay-input");
  const results = document.getElementById("results");
  const searchBtns = document.querySelectorAll("[data-search]");
  const menu = document.getElementById("menu");
  const side = document.getElementById("side");
  let pages = [];
  let lockY = 0;

  function escapeHtml(s) {
    return String(s)
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;");
  }

  function score(page, q) {
    const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!terms.length) return 1;
    const hay = `${page.title} ${page.summary} ${page.tags.join(" ")} ${page.section}`.toLowerCase();
    let s = 0;
    for (const t of terms) {
      if (!hay.includes(t)) return 0;
      if (page.title.toLowerCase().includes(t)) s += 8;
      if (page.tags.some((tag) => tag.includes(t))) s += 5;
      if (page.summary.toLowerCase().includes(t)) s += 3;
    }
    return s;
  }

  function search(q) {
    return pages
      .map((p) => ({ page: p, score: score(p, q) }))
      .filter((x) => x.score > 0)
      .sort((a, b) => b.score - a.score || a.page.title.localeCompare(b.page.title))
      .map((x) => x.page);
  }

  function renderResults(q) {
    const hits = search(q).slice(0, 12);
    if (!hits.length) {
      results.innerHTML = `<p class="empty">No matches for “${escapeHtml(q)}”</p>`;
      return;
    }
    results.innerHTML = hits
      .map(
        (p, i) => `
      <a class="hit${i === 0 ? " active" : ""}" href="${escapeHtml(p.href)}">
        <div class="title"><span>${escapeHtml(p.title)}</span><span>${escapeHtml(p.section)}</span></div>
        <div class="meta">${escapeHtml(p.summary)}</div>
        <div class="chips">${p.tags.map((t) => `<span class="tag">${escapeHtml(t)}</span>`).join("")}</div>
      </a>`
      )
      .join("");
  }

  function openSearch(prefill = "") {
    const main = document.querySelector(".main");
    lockY = main ? main.scrollTop : 0;
    document.body.classList.add("lock");
    overlay.classList.add("open");
    overlayInput.value = prefill;
    renderResults(prefill);
    requestAnimationFrame(() => {
      overlayInput.focus({ preventScroll: true });
    });
  }

  function closeSearch() {
    overlay.classList.remove("open");
    document.body.classList.remove("lock");
    const main = document.querySelector(".main");
    if (main) main.scrollTop = lockY;
  }

  fetch("search.json")
    .then((r) => r.json())
    .then((data) => {
      pages = data.pages || [];
    })
    .catch(() => {
      pages = [];
    });

  searchBtns.forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      openSearch("");
    });
  });

  overlay?.addEventListener("click", (e) => {
    if (e.target === overlay) closeSearch();
  });

  overlayInput?.addEventListener("input", () => {
    renderResults(overlayInput.value);
  });

  menu?.addEventListener("click", (e) => {
    e.preventDefault();
    side?.classList.toggle("open");
  });

  // Close mobile nav when clicking a link (no scroll jump extras)
  side?.querySelectorAll("a").forEach((a) => {
    a.addEventListener("click", () => {
      side.classList.remove("open");
    });
  });

  document.addEventListener("keydown", (e) => {
    const meta = e.metaKey || e.ctrlKey;
    if (meta && e.key.toLowerCase() === "k") {
      e.preventDefault();
      openSearch();
    }
    if (e.key === "Escape") {
      closeSearch();
      side?.classList.remove("open");
    }
    if (!overlay?.classList.contains("open")) return;

    const hits = [...results.querySelectorAll(".hit")];
    const active = results.querySelector(".hit.active");
    let idx = hits.indexOf(active);

    if (e.key === "ArrowDown") {
      e.preventDefault();
      idx = Math.min(hits.length - 1, idx + 1);
      hits.forEach((h) => h.classList.remove("active"));
      hits[idx]?.classList.add("active");
      hits[idx]?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "ArrowUp") {
      e.preventDefault();
      idx = Math.max(0, idx - 1);
      hits.forEach((h) => h.classList.remove("active"));
      hits[idx]?.classList.add("active");
      hits[idx]?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "Enter" && active) {
      e.preventDefault();
      window.location.href = active.getAttribute("href");
    }
  });
})();
