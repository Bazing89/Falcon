import { readFileSync } from 'node:fs';
import { loadEnv, type Plugin } from 'vite';

const REPO = 'https://github.com/hridaya423/kelvin';
const SPONSOR = 'https://github.com/sponsors/hridaya423';
const OPEN_HREFS = [
  REPO,
  `${REPO}/blob/main/docs/plans/2026-11-16-agent-native-eda.md`,
  `${REPO}/blob/main/docs/deviations.md`,
  SPONSOR,
];

const esc = (v: unknown) =>
  String(v ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const tag = (name: string, text: unknown) => (text ? `<${name}>${esc(text)}</${name}>` : '');
const a = (href: string, text: unknown) => `<a href="${esc(href)}">${esc(text)}</a>`;
const list = (items: string[]) => (items.length ? `<ul>${items.map((i) => `<li>${i}</li>`).join('')}</ul>` : '');
const section = (id: string, ...parts: string[]) => `<section id="${id}">${parts.join('')}</section>`;
const table = (caption: unknown, head: string[], rows: unknown[][]) =>
  `<table>${tag('caption', caption)}<thead><tr>${head.map((h) => `<th scope="col">${esc(h)}</th>`).join('')}</tr></thead>` +
  `<tbody>${rows.map((r) => `<tr><th scope="row">${esc(r[0])}</th>${r.slice(1).map((c) => `<td>${esc(c)}</td>`).join('')}</tr>`).join('')}</tbody></table>`;

export function render(c: any, version: string): string {
  if (!c.hero?.h1 || !c.faq?.items?.length) throw new Error('static content: copy.json lost hero.h1 or faq.items');
  const downloads = list(
    (c.download?.platforms ?? []).map(
      (p: any) => `${a(`${REPO}/releases/download/v${version}/${p.file}`, `${p.os} (${p.detail})`)}`,
    ),
  );
  const sources: string[] = [c.everything?.native, ...(c.everything?.importers ?? [])].filter(Boolean);

  return `<main>${[
    section('top', tag('h1', c.hero.h1), tag('p', c.hero.sub), downloads, `<p>${a(REPO, 'Source on GitHub')}</p>`),
    c.speed &&
      section(
        'speed',
        tag('h2', c.speed.h2),
        table(
          c.speed.race_caption,
          ['Job', 'KiCad 10 (s)', 'Falcon (s)'],
          c.speed.rows.map((r: any) => [r.job, r.kicad, r.falcon]),
        ),
        tag('p', c.speed.footnote),
        `<p>${a(`${REPO}/blob/main/docs/speed/scoreboard.md`, c.speed.link)}</p>`,
      ),
    c.memory &&
      section(
        'memory',
        tag('h2', c.memory.h2),
        tag('p', c.memory.sub),
        table(
          '',
          ['Job', 'KiCad 10 (MiB)', 'Falcon (MiB)'],
          [c.memory.pair, ...c.memory.rows].map((r: any) => [r.job, r.kicad_mb, r.falcon_mb]),
        ),
      ),
    c.agents &&
      section(
        'agents',
        tag('h2', c.agents.h2),
        tag('p', c.agents.sub),
        list(c.agents.stats.map((s: any) => esc(`${s.value}${s.unit} ${s.label}`))),
        `<p>${esc(c.agents.benchmark)} ${a(`${REPO}/blob/main/${c.agents.report}`, c.agents.link)}</p>`,
        list((c.agents.lines ?? []).map((l: any) => `<code>${esc(l.cmd)}</code>: ${esc(l.s)} s`)),
        tag('p', c.agents.cli),
      ),
    c.views &&
      section(
        'views',
        tag('h2', c.views.h2),
        tag('p', c.views.sub),
        list((c.views.tabs ?? []).map((t: any) => `${esc(t.name)}: ${esc(t.caption)}`)),
        tag('p', c.views.stat),
        `<p><img src="/shots/board.webp?v=${esc(version)}" srcset="${[800, 1280, 1920].map((w) => `/shots/board-${w}.webp?v=${esc(version)} ${w}w`).join(', ')}, /shots/board.webp?v=${esc(version)} 2560w" sizes="(max-width: 899px) or (orientation: portrait) calc(100vw - 40px), 70vw" width="2560" height="1600" loading="lazy" alt="The PIC programmer board in Falcon with red and blue traces and the Layers panel open"></p>`,
      ),
    c.palette && section('palette', tag('h2', c.palette.h2), tag('p', c.palette.sub)),
    c.everything &&
      section(
        'everything',
        tag('h2', c.everything.h2),
        tag('p', c.everything.sub),
        list(sources.map(esc)),
      ),
    c.open &&
      section(
        'open',
        tag('h2', c.open.h2),
        tag('p', c.open.sub),
        tag('p', c.open.sponsor),
        list((c.open.links ?? []).map((name: string, i: number) => a(OPEN_HREFS[i] ?? REPO, name))),
      ),
    section(
      'faq',
      tag('h2', c.faq.h2),
      ...c.faq.items.map((i: any) => `${tag('h3', i.q)}${tag('p', i.a)}`),
    ),
    c.download &&
      section('download', tag('h2', c.download.h2), downloads, ...Object.values(c.download.notes ?? {}).map((n) => tag('p', n))),
    `<footer><nav aria-label="Guides">${[
      a('/manual/', 'Manual'),
      a('/mcp/', 'MCP server'),
      a('/kicad/', 'Falcon vs KiCad'),
      a('/speed/', 'Speed benchmarks'),
      a('/ci/', 'GitHub Actions'),
      a('/llms.txt', 'llms.txt'),
    ].join(' · ')}</nav>${tag('p', c.legal)}</footer>`,
  ]
    .filter(Boolean)
    .join('')}</main>`;
}

export function staticContent(copyPath = 'src/content/copy.json'): Plugin {
  let version = '';
  return {
    name: 'falcon-static-content',
    configResolved(config) {
      version = loadEnv(config.mode, config.root, 'VITE_').VITE_FALCON_VERSION;
      if (!version) throw new Error('static content: VITE_FALCON_VERSION is not set');
    },
    transformIndexHtml(html, ctx) {
      if (ctx.path !== '/index.html') return html;
      const copy = JSON.parse(readFileSync(copyPath, 'utf8'));
      const marker = '<div id="app"></div>';
      if (!html.includes(marker)) throw new Error(`static content: ${marker} not found in index.html`);
      return {
        html: html.replace(marker, () => `<div id="app">${render(copy, version)}</div>`),
        tags: [
          {
            tag: 'script',
            children:
              "document.documentElement.classList.add('js');setTimeout(function(){document.documentElement.classList.remove('js')},4000)",
            injectTo: 'head',
          },
          {
            tag: 'script',
            attrs: { type: 'application/ld+json' },
            children: JSON.stringify({
              '@context': 'https://schema.org',
              '@type': 'FAQPage',
              mainEntity: copy.faq.items.map((i: { q: string; a: string }) => ({
                '@type': 'Question',
                name: i.q,
                acceptedAnswer: { '@type': 'Answer', text: i.a },
              })),
            }).replace(/</g, '\\u003c'),
            injectTo: 'head',
          },
          {
            tag: 'style',
            children:
              '.js #app>main:only-child{visibility:hidden}#app>main:only-child{max-width:44rem;margin:0 auto;padding:1rem;font:1rem/1.5 system-ui,sans-serif}#app>main:only-child img{max-width:100%;height:auto}',
            injectTo: 'head',
          },
        ],
      };
    },
  };
}
