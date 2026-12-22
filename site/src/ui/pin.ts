import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { el } from './dom';

gsap.registerPlugin(ScrollTrigger);

export function pinViews(sec: HTMLElement): void {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const stage = sec.querySelector<HTMLElement>('.stage')!;
  const tablist = sec.querySelector<HTMLElement>('.tabs')!;
  const heading = sec.querySelector<HTMLElement>('h2')!;
  const foot = sec.querySelector<HTMLElement>('.view-foot')!;
  const count = sec.querySelectorAll('.tab').length;
  gsap.matchMedia().add('(min-width: 900px) and (orientation: landscape)', () => {
    const bottom = () => foot.offsetTop + foot.offsetHeight;
    if (bottom() - heading.offsetTop > innerHeight) return;
    const rail = el('span', 'pin-rail');
    const fill = el('i');
    rail.setAttribute('aria-hidden', 'true');
    rail.hidden = true;
    rail.append(fill);
    tablist.append(rail);
    let lastView = -1;
    const st = ScrollTrigger.create({
      trigger: stage,
      pin: true,
      anticipatePin: 1,
      invalidateOnRefresh: true,
      refreshPriority: 1,
      start: () => `top+=${Math.round((heading.offsetTop + bottom()) / 2)} center`,
      end: () => `+=${Math.round(innerHeight * 1.3)}`,
      onToggle: (s) => {
        rail.hidden = !s.isActive;
      },
      onUpdate: (s) => {
        fill.style.transform = `scaleX(${s.progress})`;
        const next = Math.min(count - 1, Math.floor(s.progress * count));
        if (next !== lastView) {
          lastView = next;
          sec.dispatchEvent(new CustomEvent('falcon:view', { detail: next }));
        }
      },
    });
    const pick = (e: Event) => {
      const i = (e as CustomEvent<number>).detail;
      scrollTo({ top: st.start + ((i + 0.5) / count) * (st.end - st.start), behavior: 'instant' });
    };
    sec.addEventListener('falcon:pick', pick);
    return () => {
      sec.removeEventListener('falcon:pick', pick);
      rail.remove();
    };
  });
}
