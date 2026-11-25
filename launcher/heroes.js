export const HEROES = [
  { id: "glow", name: "Glow" },
  { id: "grid", name: "Grid" },
  { id: "plain", name: "Plain" },
];

export const DEFAULT_HERO = "glow";

export function heroById(id) {
  return (
    HEROES.find((hero) => hero.id === id) ??
    HEROES.find((hero) => hero.id === DEFAULT_HERO)
  );
}

export function applyHero(element, hero) {
  element.dataset.hero = hero.id;
}
