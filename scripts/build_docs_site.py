#!/usr/bin/env python3
"""Generate searchable HTML docs from docs/md/*.md."""
from __future__ import annotations

import html
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MD_DIR = ROOT / "docs" / "md"
HTML_DIR = ROOT / "docs" / "html"
MEDIA_DIR = ROOT / "docs" / "media"

NAV_TOP = [
    ("index.html", "Overview"),
    ("getting-started.html", "Getting started"),
    ("wizard-and-projects.html", "Wizard & projects"),
    ("scenes.html", "Scenes"),  # expanded with scene catalog children
    ("transitions-and-post.html", "Transitions & post"),
    ("audio-and-modulation.html", "Audio & modulation"),
    ("video-matte.html", "Video matte"),
    ("presets-and-themes.html", "Presets & themes"),
    ("recording-and-export.html", "Recording & export"),
    ("architecture.html", "Architecture"),
    ("shortcuts.html", "Shortcuts"),
    ("showcase.html", "Showcase"),
]


def md_to_html(text: str) -> str:
    """Minimal Markdown → HTML (headings, lists, tables, code, links, images, video)."""
    lines = text.replace("\r\n", "\n").split("\n")
    out: list[str] = []
    i = 0
    in_code = False
    code_lang = ""
    code_buf: list[str] = []
    in_ul = False
    in_ol = False
    in_table = False
    table_rows: list[list[str]] = []

    def close_lists() -> None:
        nonlocal in_ul, in_ol
        if in_ul:
            out.append("</ul>")
            in_ul = False
        if in_ol:
            out.append("</ol>")
            in_ol = False

    def flush_table() -> None:
        nonlocal in_table, table_rows
        if not table_rows:
            return
        out.append('<div class="table-wrap"><table>')
        for ri, row in enumerate(table_rows):
            tag = "th" if ri == 0 else "td"
            if ri == 1 and all(re.match(r"^:?-+:?$", c.strip()) for c in row):
                continue
            out.append("<tr>" + "".join(f"<{tag}>{inline(c.strip())}</{tag}>" for c in row) + "</tr>")
        out.append("</table></div>")
        table_rows = []
        in_table = False

    def inline(s: str) -> str:
        # Preserve raw HTML video tags
        if "<video" in s:
            return s
        s = html.escape(s)
        s = re.sub(r"`([^`]+)`", r"<code>\1</code>", s)
        s = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", s)
        s = re.sub(r"(?<!\*)\*([^*]+)\*(?!\*)", r"<em>\1</em>", s)
        s = re.sub(
            r"!\[([^\]]*)\]\(([^)]+)\)",
            lambda m: f'<img src="{md_href(m.group(2))}" alt="{m.group(1)}" loading="lazy" />',
            s,
        )
        s = re.sub(
            r"\[([^\]]+)\]\(([^)]+)\)",
            lambda m: f'<a href="{md_href(m.group(2))}">{m.group(1)}</a>',
            s,
        )
        return s

    while i < len(lines):
        line = lines[i]
        if in_code:
            if line.startswith("```"):
                body = html.escape("\n".join(code_buf))
                cls = f' class="language-{html.escape(code_lang)}"' if code_lang else ""
                out.append(f"<pre><code{cls}>{body}</code></pre>")
                in_code = False
                code_buf = []
                code_lang = ""
            else:
                code_buf.append(line)
            i += 1
            continue

        if line.startswith("```"):
            close_lists()
            flush_table()
            in_code = True
            code_lang = line[3:].strip()
            i += 1
            continue

        if line.strip().startswith("<video"):
            close_lists()
            flush_table()
            # Collect until closing tag or self-contained
            chunk = line
            while "</video>" not in chunk and i + 1 < len(lines):
                i += 1
                chunk += "\n" + lines[i]
            chunk = re.sub(
                r'(src|poster)="((?:\.\./)+media/[^"]+)"',
                lambda m: f'{m.group(1)}="{media_href(m.group(2))}"',
                chunk,
            )
            out.append(f'<div class="video-wrap">{chunk}</div>')
            i += 1
            continue

        if re.match(r"^\|(.+)\|$", line.strip()):
            close_lists()
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if not in_table:
                in_table = True
                table_rows = []
            table_rows.append(cells)
            i += 1
            continue
        elif in_table:
            flush_table()

        if not line.strip():
            close_lists()
            i += 1
            continue

        m = re.match(r"^(#{1,3})\s+(.+)$", line)
        if m:
            close_lists()
            level = len(m.group(1))
            title = m.group(2).strip()
            slug = slugify(title)
            out.append(f'<h{level} id="{slug}">{inline(title)}</h{level}>')
            i += 1
            continue

        if re.match(r"^[-*]\s+", line):
            if in_ol:
                out.append("</ol>")
                in_ol = False
            if not in_ul:
                out.append("<ul>")
                in_ul = True
            item = re.sub(r"^[-*]\s+", "", line)
            out.append(f"<li>{inline(item)}</li>")
            i += 1
            continue

        if re.match(r"^\d+\.\s+", line):
            if in_ul:
                out.append("</ul>")
                in_ul = False
            if not in_ol:
                out.append("<ol>")
                in_ol = True
            item = re.sub(r"^\d+\.\s+", "", line)
            out.append(f"<li>{inline(item)}</li>")
            i += 1
            continue

        close_lists()
        out.append(f"<p>{inline(line)}</p>")
        i += 1

    close_lists()
    flush_table()
    if in_code:
        body = html.escape("\n".join(code_buf))
        out.append(f"<pre><code>{body}</code></pre>")
    return "\n".join(out)


def slugify(title: str) -> str:
    s = title.lower()
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")
    return s or "section"


def md_href(href: str) -> str:
    if "/media/" in href or href.startswith("media/"):
        return media_href(href)
    if href.endswith(".md"):
        return href[:-3] + ".html"
    return href


def media_href(href: str) -> str:
    # Keep relative depth as authored (../media or ../../media).
    if "/media/" in href or href.startswith("media/"):
        return href
    return href


def extract_plain(md: str) -> tuple[str, list[str]]:
    """Title + searchable text blobs."""
    title = "Spectrane Docs"
    for line in md.splitlines():
        if line.startswith("# "):
            title = line[2:].strip()
            break
    # Strip fences for index
    text = re.sub(r"```.*?```", " ", md, flags=re.S)
    text = re.sub(r"<[^>]+>", " ", text)
    text = re.sub(r"[#|*`\[\]()!>_-]+", " ", text)
    text = re.sub(r"\s+", " ", text).strip()
    headings = re.findall(r"^#{1,3}\s+(.+)$", md, flags=re.M)
    return title, headings + [text]


LAYOUT_CSS = """
:root {
  --bg0: #0b0e12;
  --bg1: #12171e;
  --bg2: #1a212b;
  --line: #2a3544;
  --text: #d7dee8;
  --muted: #8b98a8;
  --ice: #7ec8e3;
  --ice-dim: #3d6f82;
  --accent: #9fd4e8;
  --warn: #c9a86c;
  --font-display: "IBM Plex Sans", "Segoe UI", sans-serif;
  --font-body: "IBM Plex Sans", "Segoe UI", sans-serif;
  --font-mono: "IBM Plex Mono", ui-monospace, monospace;
  --nav-w: 260px;
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; background: var(--bg0); color: var(--text);
  font-family: var(--font-body); font-size: 16px; line-height: 1.55; }
body {
  min-height: 100vh;
  background:
    radial-gradient(ellipse 80% 50% at 10% -10%, rgba(126,200,227,0.08), transparent 50%),
    radial-gradient(ellipse 60% 40% at 100% 0%, rgba(45,70,90,0.25), transparent 45%),
    linear-gradient(180deg, var(--bg0), #080a0d 120%);
}
a { color: var(--ice); text-decoration: none; }
a:hover { color: #b8e4f4; text-decoration: underline; }
.shell { display: grid; grid-template-columns: var(--nav-w) 1fr; min-height: 100vh; }
.nav {
  position: sticky; top: 0; align-self: start; height: 100vh;
  padding: 1.25rem 1rem 2rem; border-right: 1px solid var(--line);
  background: rgba(11,14,18,0.92); backdrop-filter: blur(10px);
  overflow-y: auto;
}
.brand {
  font-family: var(--font-display); font-weight: 600; letter-spacing: 0.04em;
  font-size: 1.15rem; color: var(--accent); margin: 0 0 0.25rem;
}
.brand span { color: var(--muted); font-weight: 400; font-size: 0.75rem; display: block; letter-spacing: 0.12em; text-transform: uppercase; margin-top: 0.15rem; }
.search-wrap { margin: 1rem 0 1.25rem; }
#q {
  width: 100%; padding: 0.55rem 0.7rem; border-radius: 4px;
  border: 1px solid var(--line); background: var(--bg2); color: var(--text);
  font-family: var(--font-mono); font-size: 0.85rem;
}
#q:focus { outline: 1px solid var(--ice-dim); border-color: var(--ice-dim); }
.nav ul { list-style: none; padding: 0; margin: 0; }
.nav li { margin: 0.15rem 0; }
.nav a {
  display: block; padding: 0.35rem 0.5rem; border-radius: 3px;
  color: var(--muted); font-size: 0.9rem; text-decoration: none;
}
.nav a:hover, .nav a.active { color: var(--text); background: var(--bg2); text-decoration: none; }
.nav a.active { border-left: 2px solid var(--ice); padding-left: calc(0.5rem - 2px); }
.nav .sub { list-style: none; padding: 0.15rem 0 0.5rem 0.65rem; margin: 0 0 0.35rem; border-left: 1px solid var(--line); }
.nav .sub a { font-size: 0.78rem; padding: 0.2rem 0.45rem; color: var(--muted); }
.nav .sub a.active { color: var(--text); background: var(--bg2); }
.main { padding: 2rem 2.5rem 4rem; max-width: 920px; }
.content h1 { font-family: var(--font-display); font-weight: 600; font-size: 2rem;
  letter-spacing: -0.02em; margin: 0 0 1rem; color: #e8eef5; }
.content h2 { font-size: 1.35rem; margin: 2rem 0 0.75rem; color: var(--accent);
  border-bottom: 1px solid var(--line); padding-bottom: 0.35rem; }
.content h3 { font-size: 1.1rem; margin: 1.5rem 0 0.5rem; color: #c5d0dc; }
.content p, .content li { color: var(--text); }
.content .muted, .content em { color: var(--muted); }
pre {
  background: var(--bg1); border: 1px solid var(--line); border-radius: 4px;
  padding: 0.9rem 1rem; overflow-x: auto; font-family: var(--font-mono); font-size: 0.82rem;
}
code { font-family: var(--font-mono); font-size: 0.88em; background: var(--bg2);
  padding: 0.1em 0.35em; border-radius: 3px; }
pre code { background: none; padding: 0; }
.table-wrap { overflow-x: auto; margin: 1rem 0; }
table { width: 100%; border-collapse: collapse; font-size: 0.92rem; }
th, td { border: 1px solid var(--line); padding: 0.45rem 0.65rem; text-align: left; }
th { background: var(--bg2); color: var(--accent); font-weight: 560; }
img { max-width: 100%; height: auto; border: 1px solid var(--line); border-radius: 2px; margin: 0.75rem 0; display: block; }
.video-wrap { margin: 1rem 0 1.5rem; }
.video-wrap video {
  width: 100%; max-width: 860px; background: #000; border: 1px solid var(--line);
  border-radius: 2px; display: block;
}
#results {
  display: none; margin: 0 0 1.5rem; padding: 0.75rem 1rem;
  background: var(--bg1); border: 1px solid var(--line); border-radius: 4px;
}
#results.visible { display: block; }
#results h2 { margin: 0 0 0.5rem; font-size: 0.95rem; border: none; color: var(--muted); }
#results ul { margin: 0; padding-left: 1.1rem; }
#results li { margin: 0.25rem 0; }
.miss { color: var(--warn); font-size: 0.85rem; }
@media (max-width: 820px) {
  .shell { grid-template-columns: 1fr; }
  .nav { position: relative; height: auto; border-right: none; border-bottom: 1px solid var(--line); }
  .main { padding: 1.25rem 1rem 3rem; }
}
"""

LAYOUT_JS = """
(function () {
  const q = document.getElementById("q");
  const results = document.getElementById("results");
  const list = document.getElementById("result-list");
  if (!q || !results || !list) return;
  let index = [];
  const indexUrl = q.getAttribute("data-index") || "search-index.json";
  const base = indexUrl.replace(/search-index\\.json$/, "");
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
      list.innerHTML = "<li class=\\"miss\\">No matches</li>";
      return;
    }
    list.innerHTML = hits.map(h => {
      const snip = (h.headings.find(x => x.toLowerCase().includes(term)) || h.title);
      return "<li><a href=\\"" + base + h.file + "\\"><strong>" + escapeHtml(h.title) + "</strong></a> — " + escapeHtml(snip) + "</li>";
    }).join("");
  }
  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;","\\"":"&quot;","'":"&#39;"}[c]));
  }
  q.addEventListener("input", run);
  q.addEventListener("keyup", run);
})();
"""


def scene_nav_entries() -> list[tuple[str, str]]:
    """(href from html root, label) for each scene page."""
    scenes_md = MD_DIR / "scenes"
    if not scenes_md.is_dir():
        return []
    entries = []
    for p in sorted(scenes_md.glob("*.md")):
        title = p.stem
        for line in p.read_text(encoding="utf-8").splitlines():
            if line.startswith("# "):
                title = line[2:].strip()
                break
        entries.append((f"scenes/{p.stem}.html", title))
    return entries


def page_shell(title: str, active: str, body: str, asset_prefix: str = "") -> str:
    """asset_prefix is '' at html root, '../' for nested pages."""
    scene_pages = scene_nav_entries()
    nav_items = []
    for file, label in NAV_TOP:
        href = asset_prefix + file
        is_scenes = file == "scenes.html"
        cls = ""
        if active == file or (is_scenes and active.startswith("scenes/")):
            cls = ' class="active"'
        nav_items.append(f'<li><a href="{href}"{cls}>{html.escape(label)}</a>')
        if is_scenes and scene_pages:
            nav_items.append('<ul class="sub">')
            for shref, slabel in scene_pages:
                scls = ' class="active"' if active == shref else ""
                nav_items.append(
                    f'<li><a href="{asset_prefix}{shref}"{scls}>{html.escape(slabel)}</a></li>'
                )
            nav_items.append("</ul>")
        nav_items.append("</li>")
    nav = "\n".join(nav_items)
    css = f"{asset_prefix}site.css"
    js = f"{asset_prefix}site.js"
    # Search index is always at html root; nested pages fetch via ../
    search_fix = f'{asset_prefix}search-index.json'
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{html.escape(title)} · Spectrane</title>
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@400;500;600&display=swap" rel="stylesheet" />
  <link rel="stylesheet" href="{css}" />
</head>
<body>
  <div class="shell">
    <aside class="nav">
      <div class="brand">Spectrane<span>Documentation</span></div>
      <div class="search-wrap">
        <input id="q" type="search" placeholder="Search docs…" autocomplete="off" data-index="{search_fix}" />
      </div>
      <ul>
{nav}
      </ul>
    </aside>
    <main class="main">
      <div id="results"><h2>Search results</h2><ul id="result-list"></ul></div>
      <article class="content">
{body}
      </article>
    </main>
  </div>
  <script src="{js}"></script>
</body>
</html>
"""


def missing_media_note(md: str) -> str:
    refs = re.findall(r"(?:\.\./)+media/((?:videos|shots)/[A-Za-z0-9._/-]+)", md)
    missing = []
    for rel in refs:
        path = MEDIA_DIR / rel
        if not path.exists():
            missing.append(rel)
    if not missing:
        return md
    note = (
        "\n\n> Media not generated yet for: "
        + ", ".join(sorted(set(missing)))
        + ". Run `./scripts/build_docs_media.sh`.\n"
    )
    parts = md.split("\n", 1)
    if len(parts) == 2 and parts[0].startswith("#"):
        return parts[0] + "\n" + note + parts[1]
    return note + md


def main() -> None:
    HTML_DIR.mkdir(parents=True, exist_ok=True)
    (HTML_DIR / "site.css").write_text(LAYOUT_CSS, encoding="utf-8")
    (HTML_DIR / "site.js").write_text(LAYOUT_JS, encoding="utf-8")

    index_data = []
    md_files = sorted(MD_DIR.rglob("*.md"))
    if not md_files:
        raise SystemExit(f"no markdown in {MD_DIR}")

    for md_path in md_files:
        rel = md_path.relative_to(MD_DIR)
        out_rel = rel.with_suffix(".html")
        out_path = HTML_DIR / out_rel
        out_path.parent.mkdir(parents=True, exist_ok=True)
        depth = len(out_rel.parts) - 1
        asset_prefix = "../" * depth
        out_name = out_rel.as_posix()

        raw = md_path.read_text(encoding="utf-8")
        raw = missing_media_note(raw)
        title, blobs = extract_plain(raw)
        body = md_to_html(raw)
        page = page_shell(title, out_name, body, asset_prefix=asset_prefix)
        out_path.write_text(page, encoding="utf-8")
        index_data.append({
            "file": out_name,
            "title": title,
            "headings": blobs[:-1],
            "body": blobs[-1][:12000],
        })
        print(f"  wrote {out_name}")

    (HTML_DIR / "search-index.json").write_text(
        json.dumps(index_data, ensure_ascii=False, indent=2), encoding="utf-8"
    )

    redirect = """<!DOCTYPE html>
<html lang="en"><head>
<meta charset="utf-8" />
<meta http-equiv="refresh" content="0; url=html/index.html" />
<title>Spectrane Docs</title>
<link rel="canonical" href="html/index.html" />
</head><body>
<p><a href="html/index.html">Spectrane documentation</a></p>
</body></html>
"""
    (ROOT / "docs" / "index.html").write_text(redirect, encoding="utf-8")
    print(f"docs site ready → {HTML_DIR / 'index.html'}")


if __name__ == "__main__":
    main()
