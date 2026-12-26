import assert from "node:assert/strict";
import { boxBetween, placeCard, placeInWindow } from "./place";

const screen = { width: 1000, height: 600 };
const card = { width: 340, height: 160 };

// Drawn from the lower right corner to the upper left one.
assert.deepEqual(boxBetween({ x: 300, y: 200 }, { x: 100, y: 50 }), {
  x: 100,
  y: 50,
  width: 200,
  height: 150,
});

const box = (x: number, y: number, width: number, height: number) => ({
  x,
  y,
  width,
  height,
});
const spot = (at: ReturnType<typeof box>, below = false) => {
  const { x, y } = placeCard(at, card, screen, below);
  return [x, y];
};
assert.deepEqual(spot(box(100, 100, 200, 150)), [310, 100], "right");
assert.deepEqual(spot(box(700, 100, 200, 150)), [350, 100], "left");
assert.deepEqual(spot(box(100, 100, 200, 150), true), [100, 260], "below");
assert.deepEqual(spot(box(100, 400, 200, 190), true), [100, 230], "above");
// Beside a box at the bottom it still fits on the screen.
assert.deepEqual(spot(box(100, 550, 200, 40)), [310, 430], "moved up");
// Around a box as large as the screen there is no room.
assert.deepEqual(spot(box(0, 0, 1000, 600)), [650, 430], "over the box");

const inWindow = (
  window: ReturnType<typeof box> | null,
  control: ReturnType<typeof box> | null,
) => {
  const { x, y } = placeInWindow(window, control, card, screen);
  return [x, y];
};
const form = box(100, 50, 600, 500);
assert.deepEqual(inWindow(form, null), [230, 370], "at its bottom");
assert.deepEqual(inWindow(form, box(300, 120, 90, 30)), [230, 370], "clear");
assert.deepEqual(
  inWindow(form, box(300, 500, 90, 30)),
  [230, 90],
  "at its top",
);
assert.deepEqual(inWindow(form, form), [230, 370], "it covers all of it");
// A window that is mostly off the screen still shows its card.
assert.deepEqual(inWindow(box(900, 500, 600, 500), null), [650, 430], "edge");
assert.deepEqual(inWindow(null, null), [330, 420], "no window");
