import assert from "node:assert/strict";
import test from "node:test";
import { hasPageMoves, movePage, storedPageOrder } from "../src/page-order.ts";

test("moving page 1 onto page 2 swaps the pages and leaves the original order intact", () => {
  const order = storedPageOrder(3);
  const updated = movePage(order, 1, 2);
  assert.deepEqual(updated, [2, 1, 3]);
  assert.deepEqual(order, [1, 2, 3]);
  assert.ok(hasPageMoves(updated));
});

test("reordering twice can restore the saved order", () => {
  const moved = movePage(storedPageOrder(5), 1, 5);
  assert.deepEqual(moved, [2, 3, 4, 5, 1]);
  const restored = movePage(moved, 1, 2);
  assert.deepEqual(restored, storedPageOrder(5));
  assert.equal(hasPageMoves(restored), false);
});

test("dropping on the same row or a missing target leaves the draft unchanged", () => {
  const order = storedPageOrder(2);
  assert.strictEqual(movePage(order, 1, 1), order);
  assert.strictEqual(movePage(order, 1, 8), order);
  assert.strictEqual(movePage(order, 8, 1), order);
  assert.equal(hasPageMoves(storedPageOrder(0)), false);
});
