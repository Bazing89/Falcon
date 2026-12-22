import copy from '../content/copy.json';
import { heroCta } from './cta';
import { el } from './dom';
import { HERO_SIZES, setShot } from './shot';
import { section, T } from './stage';

export function buildHero(): HTMLElement {
  const { sec, stage, place } = section('top', 'hero', 1280);
  const c = copy.hero;

  const h1 = place(el('h1', 'h1 m0 reveal', c.h1), { x: 800, y: 132, w: 1300, fs: T.display, align: 'c' });
  const sub = place(el('p', 'sub hero-sub m0 reveal', c.sub), { x: 800, y: 250, w: 1000, fs: T.lead, align: 'c' });

  const cta = place(heroCta(), { x: 800, y: 306, fs: T.body, align: 'c' });
  cta.classList.add('m0', 'reveal');

  const win = place(el('div', 'window tile reveal'), { x: 240, y: 416, w: 1120, fs: T.body });
  const img = el('img');
  setShot(img, 'board', HERO_SIZES);
  img.alt = 'The PIC programmer board in Falcon with red and blue traces and the Layers panel open';
  img.width = 2560;
  img.height = 1600;
  img.decoding = 'async';
  win.append(img);

  [h1, sub, cta, win].forEach((node, i) => node.style.setProperty('--d', ['0ms', '60ms', '110ms', '160ms'][i]));
  stage.append(h1, sub, cta, win);
  return sec;
}
