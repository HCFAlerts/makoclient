export const HEROES = [
  { id: "breach", name: "Mako breach", art: "breach", focus: "120,48" },
  { id: "dusk", name: "Moonrise", art: "dusk", focus: "120,72" },
  { id: "isle", name: "Floating isle", art: "isle", focus: "132,58" },
  { id: "storm", name: "Storm", art: "storm", focus: "150,70" },
  { id: "ocean", name: "Night ocean", art: "ocean", focus: "240,110", top: 30 },
];

export const DEFAULT_HERO = "breach";

export function heroById(id) {
  return (
    HEROES.find((hero) => hero.id === id) ??
    HEROES.find((hero) => hero.id === DEFAULT_HERO)
  );
}

export function applyHero(element, hero) {
  element.dataset.art = hero.art;
  element.dataset.focus = hero.focus;
  if (hero.top === undefined) delete element.dataset.top;
  else element.dataset.top = String(hero.top);
  element.dataset.hero = hero.id;
}
