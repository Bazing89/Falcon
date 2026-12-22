import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { setScrolling, Slab } from './engine';
import './slab.css';

gsap.registerPlugin(ScrollTrigger);

type Scene = (slab: Slab, reduced: boolean) => void;

const HOLD = 0.36;
const POUR = 1.9;
const BAND = '(max-width: 899px), (orientation: portrait)';
const FRONT = 0.76;
const RAIL_PER = 40;
const live = new Set<Slab>();
const slabs: Slab[] = [];

function run(slab: Slab, tween: gsap.core.Animation): gsap.core.Animation {
  const update = tween.eventCallback('onUpdate') as (() => void) | null;
  tween.eventCallback('onStart', () => live.add(slab));
  tween.eventCallback('onUpdate', () => {
    update?.();
    live.add(slab);
    slab.dirty = true;
  });
  return tween;
}

function settle(slab: Slab, seconds = 2.4): void {
  gsap.delayedCall(seconds, () => live.delete(slab));
}

function once(slab: Slab, start: string, play: () => void): void {
  ScrollTrigger.create({ trigger: slab.canvas, start, once: true, onEnter: play });
}

const scenes: Record<string, Scene> = {
  intro(slab, reduced) {
    const end = slab.manifest.t_word_end as number;
    slab.hold[1] = HOLD;
    slab.hold[2] = HOLD;
    slab.done[1] = end - 0.25;
    slab.done[2] = end + 0.4;
    if (reduced || document.documentElement.classList.contains('is-live')) return;
    slab.attachDirect();
    const total = end + 0.55;
    const tween = run(slab, gsap.fromTo(slab, { time: 0 }, { time: total, duration: total / 1.3, ease: 'none' }));
    tween.eventCallback('onComplete', () => window.dispatchEvent(new Event('falcon:intro-done')));
    const mo = new MutationObserver(() => {
      if (!document.documentElement.classList.contains('is-live')) return;
      mo.disconnect();
      slab.detachDirect(!document.documentElement.classList.contains('is-instant'));
      for (const s of slabs) if (s !== slab && s.visible) s.dirty = true;
      gsap.delayedCall(0.9, () => {
        tween.kill();
        live.delete(slab);
        const idx = slabs.indexOf(slab);
        if (idx >= 0) slabs.splice(idx, 1);
        const root = slab.canvas.parentElement;
        slab.dispose();
        if (root?.id === 'intro') root.remove();
      });
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
  },

  hero(slab) {
    slab.time = 30;
  },

  speed(slab, reduced) {
    const m = slab.manifest as unknown as { t0: number; dur: number; chart_end: number; ends: number[]; rows: { falcon: number; kicad: number }[] };
    slab.hold[13] = HOLD;
    slab.done[13] = m.chart_end;
    m.rows.forEach((r, i) => {
      slab.hold[1 + 2 * i] = HOLD;
      slab.hold[2 + 2 * i] = HOLD;
      slab.done[1 + 2 * i] = r.falcon;
      slab.done[2 + 2 * i] = r.kicad;
    });
    const sec = slab.canvas.closest('section')!;
    const rows = m.rows.map((r, i) => {
      const q = (s: string) => sec.querySelector<HTMLElement>(`${s}[data-row="${i}"]`);
      const kel = q('.lab--falcon')?.querySelector<HTMLElement>('.t') ?? null;
      const kic = q('.lab--kicad')?.querySelector<HTMLElement>('.t') ?? null;
      return {
        r,
        kel,
        kic,
        mult: q('.mult'),
        kelV: Number(kel?.textContent),
        kicV: Number(kic?.textContent),
        kelTxt: '',
        kicTxt: '',
        multOn: false,
      };
    });
    const fmt = (v: number, ref: number) => (ref >= 10 ? v.toFixed(1) : v.toFixed(2));
    const end = m.t0 + m.dur + 2.6;
    if (reduced) {
      slab.time = 30;
      return;
    }
    const chart = Array.from(sec.querySelectorAll<HTMLElement>('.ev-row'));
    const chartOn = chart.map(() => false);
    const sync = () => {
      for (let i = 0; i < chart.length; i++) {
        const on = slab.time >= m.ends[i];
        if (on !== chartOn[i]) {
          chartOn[i] = on;
          chart[i].classList.toggle('is-on', on);
        }
      }
      const f = Math.max(0, (slab.time - m.t0) / m.dur);
      const done = f >= 1;
      for (const x of rows) {
        const s = f * x.kicV;
        if (x.kel) {
          const txt = fmt(Math.min(s, x.kelV), x.kelV);
          if (txt !== x.kelTxt) {
            x.kelTxt = txt;
            x.kel.textContent = txt;
          }
        }
        if (x.kic) {
          const txt = fmt(Math.min(s, x.kicV), x.kicV);
          if (txt !== x.kicTxt) {
            x.kicTxt = txt;
            x.kic.textContent = txt;
          }
        }
        if (x.mult && done !== x.multOn) {
          x.multOn = done;
          x.mult.classList.toggle('is-on', done);
        }
      }
    };
    sec.classList.add('is-armed');
    slab.time = 0;
    sync();
    once(slab, 'top 62%', () => {
      const tween = run(slab, gsap.fromTo(slab, { time: 0 }, { time: end, duration: Math.min(end, POUR), ease: 'none' }));
      tween.eventCallback('onUpdate', () => {
        live.add(slab);
        slab.dirty = true;
        sync();
      });
      tween.eventCallback('onComplete', () => settle(slab, 0.2));
    });
  },

  memory(slab, reduced) {
    const m = slab.manifest as unknown as { kicad_done: number; falcon_done: number };
    slab.hold[1] = HOLD;
    slab.hold[2] = HOLD;
    slab.done[1] = m.kicad_done;
    slab.done[2] = m.falcon_done;
    if (reduced) {
      slab.time = 30;
      return;
    }
    slab.time = 0;
    const end = m.kicad_done + 2.4;
    const sec = slab.canvas.closest('section')!;
    const falcon = sec.querySelector('.pair-mb')!;
    const kicad = sec.querySelector('.pair-big span:last-child')!;
    sec.classList.add('is-armed');
    let kOn = false;
    let cOn = false;
    const onUpdate = () => {
      const nextK = slab.time >= m.falcon_done;
      if (nextK !== kOn) {
        kOn = nextK;
        falcon.classList.toggle('is-on', nextK);
      }
      const nextC = slab.time >= m.kicad_done;
      if (nextC !== cOn) {
        cOn = nextC;
        kicad.classList.toggle('is-on', nextC);
      }
    };
    once(slab, 'top 62%', () => {
      run(slab, gsap.fromTo(slab, { time: 0 }, { time: end, duration: Math.min(end, POUR), ease: 'none', onUpdate, onComplete: () => settle(slab, 0.2) }));
    });
  },

  agents(slab, reduced) {
    const m = slab.manifest as unknown as { t0: number; tune: number; end: number; lead: { pts: number[][]; t0: number; v: number } };
    slab.hold[1] = 0.4;
    slab.done[1] = m.end + 0.2;
    const sec = slab.canvas.closest('section')!;
    const cursor = sec.querySelector<HTMLElement>('#agent-cursor');
    const steps = Array.from(sec.querySelectorAll<HTMLElement>('.task-step'));
    const marks = [m.t0, m.tune, m.end];
    const pts = m.lead.pts;
    const total = pts[pts.length - 1][2];
    let shown = -1;
    let lastTranslate = '';
    const place = () => {
      const stage = slab.time >= m.end ? 3 : marks.filter((t) => slab.time >= t).length - (slab.time >= m.t0 ? 1 : 0);
      const at = slab.time < m.t0 ? -1 : stage;
      if (at !== shown) {
        shown = at;
        steps.forEach((li, i) => {
          li.dataset.state = at === 3 || i < at ? 'done' : i === at ? 'on' : 'idle';
        });
      }
      if (!cursor) return;
      const s = Math.min(total, Math.max(0, (slab.time - m.lead.t0) * m.lead.v));
      let i = 0;
      while (i < pts.length - 2 && pts[i + 1][2] < s) i++;
      const a = pts[i];
      const b = pts[i + 1];
      const f = b[2] > a[2] ? (s - a[2]) / (b[2] - a[2]) : 0;
      const x = a[0] + (b[0] - a[0]) * f + 4;
      const y = a[1] + (b[1] - a[1]) * f + 4;
      const tr = `${((x - 856) / 16).toFixed(3)}cqw ${((y - 500) / 16).toFixed(3)}cqw`;
      if (tr !== lastTranslate) {
        lastTranslate = tr;
        cursor.style.translate = tr;
      }
    };
    if (reduced) {
      slab.time = 30;
      place();
      return;
    }
    slab.time = 0;
    place();
    const tl = gsap.timeline({ paused: true, onComplete: () => { live.delete(slab); } });
    tl.fromTo(slab, { time: 0 }, { time: m.end + 3.2, duration: m.end + 3.2, ease: 'none' });
    tl.eventCallback('onUpdate', () => {
      slab.dirty = true;
      place();
    });
    ScrollTrigger.create({
      trigger: slab.canvas,
      start: 'top 70%',
      end: 'bottom 10%',
      onToggle: (st) => {
        if (st.isActive) {
          live.add(slab);
          if (tl.totalProgress() === 1) tl.restart();
          else tl.play();
        } else {
          tl.pause();
          live.delete(slab);
        }
      },
    });
  },

  views(slab) {
    slab.time = 30;
  },

  palette(slab, reduced) {
    slab.time = 30;
    if (reduced) return;
    const m = slab.manifest as unknown as { ends: number[] };
    window.addEventListener('falcon:fire', (e) => {
      const d = (e as CustomEvent<{ slab: string; group: number }>).detail;
      if (d.slab !== 'palette') return;
      const g = Math.max(1, Math.min(8, d.group));
      const end = m.ends[g - 1];
      const o = { p: 1 };
      gsap.killTweensOf(o);
      run(slab, gsap.to(o, { p: end + 1.4, duration: (end - 1) * 1.3 + 0.9, ease: 'power1.out', onUpdate: () => { slab.pulse[g] = o.p; }, onComplete: () => { slab.pulse[g] = -10; settle(slab, 0.1); } }));
    });
  },

  everything(slab, reduced) {
    scenes.download(slab, reduced);
  },

  download(slab, reduced) {
    const m = slab.manifest as unknown as { end: number };
    slab.hold[1] = 0.4;
    slab.done[1] = m.end;
    if (reduced) {
      slab.time = 30;
      return;
    }
    slab.time = 0;
    const end = m.end + 2.2;
    once(slab, 'top 62%', () => {
      run(slab, gsap.fromTo(slab, { time: 0 }, { time: end, duration: Math.min(end, POUR), ease: 'none', onComplete: () => settle(slab, 0.2) }));
    });
  },
};

export function introWord(): DOMRect | null {
  const slab = slabs.find((s) => s.name === 'intro' || s.name === 'intro-m');
  const w = slab?.manifest?.word as number[] | undefined;
  if (!slab || !w) return null;
  const [x0, y0] = slab.toClient(w[0], w[1]);
  const [x1, y1] = slab.toClient(w[0] + w[2], w[1] + w[3]);
  return new DOMRect(x0, y0, x1 - x0, y1 - y0);
}

export async function mountSlabs(): Promise<void> {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const portrait = window.innerHeight > window.innerWidth;
  const canvases = Array.from(document.querySelectorAll<HTMLCanvasElement>('canvas[data-slab]'));
  let measure = true;
  let docHeight = document.documentElement.scrollHeight;

  const boot = async (canvas: HTMLCanvasElement, now: boolean) => {
    const key = canvas.dataset.slab!;
    if (getComputedStyle(canvas).display === 'none') return;
    let slab: Slab;
    try {
      slab = new Slab(canvas, key === 'intro' && portrait ? 'intro-m' : key);
    } catch {
      canvas.classList.add('is-off');
      if (key === 'intro') window.dispatchEvent(new Event('falcon:intro-done'));
      return;
    }
    slabs.push(slab);
    measure = true;
    try {
      await slab.load(now);
    } catch {
      const idx = slabs.indexOf(slab);
      if (idx >= 0) slabs.splice(idx, 1);
      slab.dispose();
      canvas.classList.add('is-off');
      if (key === 'intro') window.dispatchEvent(new Event('falcon:intro-done'));
      return;
    }
    const focus = slab.manifest.focus as [number, number] | undefined;
    if (focus) slab.focus = focus;
    const view = slab.manifest.view as [number, number, number] | undefined;
    const band = window.matchMedia(BAND);
    const applyView = () => {
      slab.view = band.matches && view ? view : null;
      slab.rail.set(slab.manifest.rail && !band.matches && !reduced ? [0, 0, 1, 0] : [1e5, 1e5, 1, 0]);
      slab.invalidateFull();
    };
    applyView();
    band.addEventListener('change', applyView);
    measure = true;
    scenes[key]?.(slab, reduced);
    slab.dirty = true;
  };

  const introDone = document.documentElement.classList.contains('is-live');
  const immediate = canvases.filter((c) => (introDone ? c.dataset.slab === 'hero' : c.dataset.slab === 'intro'));
  const heroBg = introDone ? [] : canvases.filter((c) => c.dataset.slab === 'hero');
  const rest = canvases.filter((c) => !immediate.includes(c) && !heroBg.includes(c) && c.dataset.slab !== 'intro');
  const lazy = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        lazy.unobserve(e.target);
        void boot(e.target as HTMLCanvasElement, false);
      }
    },
    { rootMargin: '120% 0px' },
  );

  const flow = { open: reduced || introDone ? 1 : 0, heat: 0 };
  const pour = () => gsap.to(flow, { open: 1, duration: 1.4, ease: 'power2.out' });
  if (!flow.open) {
    const mo = new MutationObserver(() => {
      if (!document.documentElement.classList.contains('is-live')) return;
      mo.disconnect();
      if (document.documentElement.classList.contains('is-instant')) flow.open = 1;
      else pour();
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
  }

  const reach = window.matchMedia(BAND).matches ? 2.5 : 14;
  let lastY = -1;
  let lastClock = 0;
  let movingUntil = 0;
  let emaMs = 16.7;
  let tier = 0;
  let frameNum = 0;
  let drewPrev = false;

  gsap.ticker.add((clock) => {
    frameNum++;
    const rawDt = clock - lastClock;
    if (drewPrev && rawDt > 0.004 && rawDt < 0.5) {
      emaMs += (rawDt * 1000 - emaMs) * 0.15;
      if (tier === 0 && emaMs > 24) tier = 1;
      else if (tier === 1 && emaMs > 42) tier = 2;
      else if (tier === 2 && emaMs < 26) tier = 1;
      else if (tier === 1 && emaMs < 18) tier = 0;
    }
    const dt = Math.min(0.1, Math.max(0.001, rawDt));
    lastClock = clock;
    const y = window.scrollY;
    const moved = y !== lastY;
    const vh = window.innerHeight;
    const want = Math.max(lastY < 0 ? 0 : Math.min(1, Math.abs(y - lastY) / dt / 1600), flow.open > 0 && flow.open < 1 ? 0.9 : 0);
    flow.heat += (want - flow.heat) * (want > flow.heat ? 0.4 : 1 - Math.exp(-dt / 0.28));
    if (want === 0 && flow.heat < 0.015) flow.heat = 0;
    const flowing = flow.heat > 0;
    if (moved || measure) {
      if (measure) docHeight = document.documentElement.scrollHeight;
      measure = false;
      for (const slab of slabs) {
        const r = slab.syncRect();
        const visible = r.bottom > -0.1 * vh && r.top < 1.1 * vh;
        if (visible !== slab.visible) slab.dirty = true;
        slab.visible = visible;
        const far = r.bottom < -reach * vh || r.top > (reach + 1) * vh;
        if (far !== slab.parked && slab.name !== 'intro' && slab.name !== 'intro-m') slab.park(far);
      }
    }
    let front = NaN;
    for (const slab of slabs) {
      if (!slab.visible || !slab.ready || slab.rail[1] > 9e4 || !(moved || flowing || slab.dirty)) continue;
      if (Number.isNaN(front)) {
        const max = Math.max(1, docHeight - vh);
        const end = Math.min(1, Math.max(0, (y - max) / (0.6 * vh) + 1));
        front = vh * (-0.08 + (FRONT + (1.1 - FRONT) * end + 0.08) * flow.open);
      }
      const now = slab.toLocalY(front) / RAIL_PER;
      const nextZ = (28 + 62 * flow.heat) / RAIL_PER;
      const nextW = 0.3 + 0.56 * flow.heat;
      const changed =
        Math.abs(now - slab.rail[0]) > 0.015 ||
        now > slab.rail[1] + 0.015 ||
        Math.abs(nextW - slab.rail[3]) > 0.004;
      slab.rail[0] = now;
      slab.rail[1] = Math.max(slab.rail[1], now);
      slab.rail[2] = nextZ;
      slab.rail[3] = nextW;
      if (changed && slab.railHot) slab.dirty = true;
    }
    if (moved) {
      movingUntil = clock + 0.14;
      lastY = y;
      for (const slab of slabs) {
        if (slab.visible && (Number.isNaN(slab.lastTop) || Math.abs(slab.rect.top - slab.lastTop) > 0.5)) {
          slab.dirty = true;
        }
      }
    }
    const moving = clock < movingUntil;
    setScrolling(moving);
    const motionCap = tier === 2 ? 0.52 : tier === 1 ? 0.72 : 1;
    const throttle = tier === 2 ? 3 : tier === 1 ? 2 : 1;
    let drew = 0;
    let drewMoving = false;
    for (let i = 0; i < slabs.length; i++) {
      const slab = slabs[(i + frameNum) % slabs.length];
      if (!slab.visible || !slab.ready) continue;
      const active = live.has(slab);
      const warm = slab.warm;
      const initial = !slab.hasFullFrame && slab.name !== 'intro' && slab.name !== 'intro-m';
      const sharpen = !moving && !active && !warm && slab.fuzzy;
      if (!slab.dirty && !active && !warm && !sharpen && !initial) continue;
      if (!initial && !active && throttle > 1) {
        if (moving) {
          if (drewMoving || frameNum % throttle !== 0) continue;
        } else if (!slab.dirty && warm && frameNum % throttle !== 0) {
          continue;
        }
      }
      const cap = sharpen ? 1 : moving || active || warm ? motionCap : 1;
      slab.draw(clock, moving, cap);
      if (moving && !active && !initial) drewMoving = true;
      drew++;
    }
    drewPrev = drew > 0;
  });

  if (!reduced) {
    window.addEventListener(
      'pointermove',
      (e) => {
        if (e.pointerType === 'touch') return;
        for (const slab of slabs) if (slab.visible && slab.ready) slab.pointer(e.clientX, e.clientY, true);
      },
      { passive: true },
    );
    document.documentElement.addEventListener('pointerleave', () => {
      for (const slab of slabs) if (slab.ready) slab.pointer(-9999, -9999, false);
    });
  }
  window.addEventListener('resize', () => {
    measure = true;
    for (const slab of slabs) slab.invalidateFull();
  });
  document.addEventListener('toggle', () => { measure = true; }, true);
  ScrollTrigger.addEventListener('refresh', () => { measure = true; });

  await Promise.all(immediate.map((c) => boot(c, true)));
  for (const c of heroBg) void boot(c, false);
  for (const c of rest) lazy.observe(c);
}
