import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';

const SITE = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = resolve(SITE, '..', 'docs', 'manual');
const BASE = '/manual/';

export const PAGES = [
  { file: 'README.md', slug: '', label: 'Overview', sub: 'Index and quick answers' },
  { file: 'window.md', slug: 'window', label: 'The window', sub: 'Views, split view, search' },
  { file: 'schematic.md', slug: 'schematic', label: 'Schematic editing', sub: 'Place, wire, annotate' },
  { file: 'board.md', slug: 'board', label: 'Board and routing', sub: 'Place, route, fill, tune' },
  { file: 'checks.md', slug: 'checks', label: 'Checks', sub: 'DRC, ERC and parity' },
  { file: 'fabrication.md', slug: 'fabrication', label: 'Fabrication output', sub: 'Gerbers, fab bundle, 3D' },
  { file: 'ai.md', slug: 'ai', label: 'Working with AI', sub: 'Agent bar, MCP, command line' },
  { file: 'from-kicad-and-altium.md', slug: 'from-kicad-and-altium', label: 'From KiCad and Altium', sub: 'Terms and shortcuts' },
  { file: 'keyboard-shortcuts.md', slug: 'keyboard-shortcuts', label: 'Keyboard shortcuts', sub: 'Every default key' },
  { file: 'command-line.md', slug: 'command-line', label: 'Command line', sub: 'falcon commands and flags' },
];

const hrefOf = (slug) => (slug ? `${BASE}${slug}/` : BASE);
const esc = (v) => v.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const LANGS = { sh: 'Shell', bash: 'Shell', json: 'JSON', toml: 'TOML', yaml: 'YAML', text: 'Output' };

function plain(tokens) {
  return tokens.map((t) => (t.tokens ? plain(t.tokens) : (t.text ?? ''))).join('');
}

function slugger() {
  const used = new Map();
  return (text) => {
    const base = text.toLowerCase().replace(/[^a-z0-9 _-]/g, '').trim().replace(/[ _]+/g, '-').replace(/-+/g, '-') || 'section';
    const n = used.get(base) ?? 0;
    used.set(base, n + 1);
    return n ? `${base}-${n}` : base;
  };
}

function link(href) {
  const m = href.match(/^([\w-]+)\.md(#.*)?$/);
  if (!m) return href;
  const page = PAGES.find((p) => p.file.toLowerCase() === `${m[1]}.md`.toLowerCase());
  if (!page) throw new Error(`manual: link to ${href} names no page`);
  return `${hrefOf(page.slug)}${m[2] ?? ''}`;
}

function marked() {
  const id = slugger();
  return new Marked({
    gfm: true,
    renderer: {
      heading({ tokens, depth }) {
        const inner = this.parser.parseInline(tokens);
        return `<h${depth} id="${id(plain(tokens))}">${inner}</h${depth}>\n`;
      },
      link({ href, title, tokens }) {
        const to = link(href);
        const external = /^https?:/.test(to);
        return `<a href="${esc(to)}"${title ? ` title="${esc(title)}"` : ''}${external ? ' rel="noopener"' : ''}>${this.parser.parseInline(tokens)}</a>`;
      },
      image({ href, text }) {
        const src = href.startsWith('images/') ? `${BASE}${href}` : href;
        return `<figure class="shot"><div class="shot-frame"><img src="${esc(src)}" alt="${esc(text)}" width="1440" height="900" loading="lazy" /></div><figcaption>${esc(text)}</figcaption></figure>`;
      },
      code({ text, lang }) {
        const name = LANGS[lang ?? 'text'] ?? lang ?? 'Output';
        return `<div class="term" data-name="${esc(name)}" data-copy><div class="term-head"><span>${esc(name)}</span></div><pre><code>${esc(text)}</code></pre></div>\n`;
      },
      blockquote({ tokens }) {
        return `<div class="note">${this.parser.parse(tokens)}</div>\n`;
      },
      list({ ordered, items }) {
        const body = items.map((item) => `<li>${this.parser.parse(item.tokens, !!item.loose).replace(/^<p>([\s\S]*)<\/p>\n?$/, '$1')}</li>`).join('\n');
        return ordered ? `<ol>\n${body}\n</ol>\n` : `<ul class="dots">\n${body}\n</ul>\n`;
      },
      table({ header, rows }) {
        const cell = (c, tag, extra = '') => `<${tag}${extra}${c.align ? ` style="text-align:${c.align}"` : ''}>${this.parser.parseInline(c.tokens)}</${tag}>`;
        const head = header.map((c) => cell(c, 'th', ' scope="col"')).join('');
        const body = rows.map((row) => `<tr>${row.map((c, i) => (i === 0 ? cell(c, 'th', ' scope="row"') : cell(c, 'td'))).join('')}</tr>`).join('\n');
        return `<div class="table-wrap"><table class="dt dt--wide"><thead><tr>${head}</tr></thead><tbody>\n${body}\n</tbody></table></div>\n`;
      },
    },
  });
}

function describe(html) {
  const lead = html.match(/<p>([\s\S]*?)<\/p>/)?.[1] ?? '';
  const text = lead.replace(/<[^>]+>/g, '').replace(/&quot;/g, '"').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/\s+/g, ' ').trim();
  if (text.length <= 158) return text;
  return `${text.slice(0, 155).replace(/\s+\S*$/, '')}...`;
}

export function render(page) {
  const source = readFileSync(join(SOURCE, page.file), 'utf8');
  const html = marked().parse(source);
  const h1 = html.match(/<h1 id="[^"]*">([\s\S]*?)<\/h1>/);
  if (!h1) throw new Error(`manual: ${page.file} has no title`);
  const title = h1[1].replace(/<[^>]+>/g, '');
  const body = html.replace(/(<\/h1>\n)<p>/, '$1<p class="doc-lead">').replace(/<h1 id="[^"]*">/, '<h1>');
  const description = describe(html);
  return `<!doctype html>
<!-- Generated by site/scripts/manual.mjs from docs/manual/${page.file}. Edit the Markdown file, then run pnpm manual. -->
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${esc(title)} | Falcon</title>
    <meta name="description" content="${esc(description)}" />
    <style>html { background: #ededee; }</style>
    <script type="module" src="/src/docs/main.ts"></script>
  </head>
  <body>
    <main id="doc" class="doc">
${body}    </main>
  </body>
</html>
`;
}

export function build() {
  const listed = new Set(PAGES.map((p) => p.file));
  const found = readdirSync(SOURCE).filter((f) => f.endsWith('.md'));
  for (const file of found) if (!listed.has(file)) throw new Error(`manual: ${file} is not in PAGES of scripts/manual.mjs`);
  for (const file of listed) if (!found.includes(file)) throw new Error(`manual: ${file} is in PAGES but missing from docs/manual`);
  const files = new Map();
  for (const page of PAGES) files.set(join('manual', page.slug, 'index.html'), render(page));
  const ids = new Map(PAGES.map((p) => [hrefOf(p.slug), new Set([...files.get(join('manual', p.slug, 'index.html')).matchAll(/ id="([^"]+)"/g)].map((m) => m[1]))]));
  for (const page of PAGES) {
    const html = files.get(join('manual', page.slug, 'index.html'));
    for (const [, target, anchor] of html.matchAll(/href="(\/manual\/[^"#]*|)(?:#([^"]*))?"/g)) {
      const at = target || hrefOf(page.slug);
      if (!ids.has(at)) throw new Error(`manual: ${page.file} links to ${at}, which is no page`);
      if (anchor && !ids.get(at).has(anchor)) throw new Error(`manual: ${page.file} links to ${at}#${anchor}, which is no heading`);
    }
  }
  const pages = PAGES.map((p) => ({ href: hrefOf(p.slug), label: p.label, sub: p.sub }));
  files.set(join('src', 'content', 'manual.json'), `${JSON.stringify(pages, null, 2)}\n`);
  return files;
}

export function images() {
  const dir = join(SOURCE, 'images');
  return existsSync(dir) ? readdirSync(dir).filter((f) => !f.startsWith('.')).map((f) => [join(dir, f), join('public', 'manual', 'images', f)]) : [];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (!existsSync(SOURCE)) {
    console.log('manual: docs/manual is not here; keeping the generated pages');
    process.exit(0);
  }
  for (const [file, text] of build()) {
    const target = join(SITE, file);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
  rmSync(join(SITE, 'public', 'manual', 'images'), { recursive: true, force: true });
  for (const [from, to] of images()) {
    mkdirSync(dirname(join(SITE, to)), { recursive: true });
    copyFileSync(from, join(SITE, to));
  }
  console.log(`manual: wrote ${PAGES.length} pages`);
}
