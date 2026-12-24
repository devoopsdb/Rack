import { describe, expect, it } from "vitest";
import { computePopoverPosition } from "./popover";

function rect(partial: Partial<DOMRect>): DOMRect {
  return {
    x: 0,
    y: 0,
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    width: 0,
    height: 0,
    toJSON: () => ({}),
    ...partial,
  } as DOMRect;
}

describe("computePopoverPosition", () => {
  it("should place the popover below the anchor when it fits", () => {
    const pos = computePopoverPosition(
      rect({ left: 100, top: 80, bottom: 120, width: 200, height: 40 }),
      { width: 200, height: 150 },
      { width: 1024, height: 700 },
    );
    expect(pos).toEqual({ top: 124, left: 100, width: 200 });
  });

  it("should flip above the anchor near the bottom of the viewport", () => {
    const pos = computePopoverPosition(
      rect({ left: 100, top: 600, bottom: 640, width: 180, height: 40 }),
      { width: 180, height: 150 },
      { width: 1024, height: 700 },
    );
    expect(pos.top).toBe(446);
    expect(pos.left).toBe(100);
  });

  it("should clamp horizontally within the viewport and match width when asked", () => {
    const pos = computePopoverPosition(
      rect({ left: 950, top: 100, bottom: 140, width: 300, height: 40 }),
      { width: 300, height: 120 },
      { width: 1024, height: 700 },
      { margin: 8, matchWidth: true },
    );
    expect(pos.left).toBe(716);
    expect(pos.width).toBe(300);
  });

  it("should clamp short viewport top to the margin", () => {
    const pos = computePopoverPosition(
      rect({ left: 20, top: 80, bottom: 120, width: 200, height: 40 }),
      { width: 200, height: 650 },
      { width: 800, height: 600 },
    );
    expect(pos.top).toBe(8);
    expect(pos.left).toBe(20);
  });
});
