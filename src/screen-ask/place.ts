export type Size = { width: number; height: number };
export type Box = Size & { x: number; y: number };

/** Between the box and the card, and between the card and the screen's edge. */
const GAP = 10;

const within = (at: number, length: number, room: number) =>
  Math.max(GAP, Math.min(at, room - length - GAP));

/** The box between two corners, whichever way it was drawn. */
export const boxBetween = (
  a: { x: number; y: number },
  b: { x: number; y: number },
): Box => ({
  x: Math.min(a.x, b.x),
  y: Math.min(a.y, b.y),
  width: Math.abs(a.x - b.x),
  height: Math.abs(a.y - b.y),
});

/** Where the step-by-step helper's card goes: at the bottom of the window it
 *  works in, or at its top when it would hide the control in use. */
export const placeInWindow = (
  window: Box | null,
  control: Box | null,
  card: Size,
  screen: Size,
): Box => {
  const around = window ?? { x: 0, y: 0, ...screen };
  const x = within(
    around.x + (around.width - card.width) / 2,
    card.width,
    screen.width,
  );
  const bottom = within(
    around.y + around.height - card.height - 2 * GAP,
    card.height,
    screen.height,
  );
  const top = within(around.y + 4 * GAP, card.height, screen.height);
  const hides = (y: number) =>
    control !== null &&
    x < control.x + control.width + GAP &&
    x + card.width + GAP > control.x &&
    y < control.y + control.height + GAP &&
    y + card.height + GAP > control.y;
  return { ...card, x, y: hides(bottom) && !hides(top) ? top : bottom };
};

/** Where the card goes: beside the box where there is room for it (`below` for
 *  the small one), else over the box's lower right corner. */
export const placeCard = (
  box: Box,
  card: Size,
  screen: Size,
  below: boolean,
): Box => {
  const right = box.x + box.width + GAP;
  const left = box.x - card.width - GAP;
  const under = box.y + box.height + GAP;
  const over = box.y - card.height - GAP;
  const x = within(box.x, card.width, screen.width);
  const y = within(box.y, card.height, screen.height);
  const spots = [
    { x: right, y, fits: right + card.width + GAP <= screen.width },
    { x: left, y, fits: left >= GAP },
    { x, y: under, fits: under + card.height + GAP <= screen.height },
    { x, y: over, fits: over >= GAP },
  ];
  if (below) spots.unshift(...spots.splice(2));
  const spot = spots.find(({ fits }) => fits) ?? {
    x: within(right - card.width - 2 * GAP, card.width, screen.width),
    y: within(under - card.height - 2 * GAP, card.height, screen.height),
  };
  return { ...card, x: spot.x, y: spot.y };
};
