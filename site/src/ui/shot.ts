import shots from '../../public/shots/index.json';
import { el } from './dom';

export const shotUrl = (name: string) => `/shots/${name}.webp?v=${import.meta.env.VITE_FALCON_VERSION}`;

const NARROW = '(max-width: 899px) or (orientation: portrait)';
export const HERO_SIZES = `${NARROW} calc(100vw - 40px), 70vw`;
const VIEW_SIZES = `${NARROW} calc(100vw - 40px), 58vw`;

function srcset(name: string): string {
  const width = shots.find((s) => s.name === name)?.width ?? 2560;
  const v = import.meta.env.VITE_FALCON_VERSION;
  return [...[800, 1280, 1920].filter((w) => w < width).map((w) => `/shots/${name}-${w}.webp?v=${v} ${w}w`), `${shotUrl(name)} ${width}w`].join(', ');
}

export function setShot(img: HTMLImageElement, name: string, sizes: string): void {
  img.sizes = sizes;
  img.srcset = srcset(name);
  img.src = shotUrl(name);
}

export function preload(host: Element, names: string[]): void {
  const io = new IntersectionObserver(
    ([e]) => {
      if (!e.isIntersecting) return;
      io.disconnect();
      for (const n of names) setShot(new Image(), n, VIEW_SIZES);
    },
    { rootMargin: '100% 0px' },
  );
  io.observe(host);
}

export function crossfade(win: HTMLElement): (name: string, alt: string) => void {
  const imgs = [el('img'), el('img')];
  for (const img of imgs) {
    img.width = 2560;
    img.height = 1600;
    img.decoding = 'async';
    win.append(img);
  }
  let front = 0;
  let token = 0;
  let current = '';

  return (name, alt) => {
    if (name === current) {
      imgs[front].alt = alt;
      return;
    }
    current = name;
    const mine = ++token;
    const back = imgs[1 - front];
    let shown = false;
    // Forced by the HTML image element: a cached source is `complete` at once and still fires `load`.
    const reveal = () => {
      if (mine !== token || shown) return;
      shown = true;
      back.alt = alt;
      back.classList.add('on');
      imgs[front].classList.remove('on');
      imgs[front].alt = '';
      front = 1 - front;
    };
    back.onload = reveal;
    back.onerror = () => {
      back.onerror = null;
      setShot(back, 'board', VIEW_SIZES);
    };
    setShot(back, name, VIEW_SIZES);
    if (back.complete && back.naturalWidth > 0) reveal();
  };
}
