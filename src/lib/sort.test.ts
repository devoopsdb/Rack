import { describe, expect, it } from "vitest";
import { azCompare, foldKey } from "./sort";

describe("sort", () => {
  it("should fold comparison keys including AZ i-graphemes", () => {
    expect(foldKey("İSTANBUL")).toBe("istanbul");
    expect(foldKey("IŞIQ")).toBe("işiq");
    expect(foldKey("ılıq")).toBe("iliq");
    expect(foldKey("I\u0307STANBUL")).toBe("istanbul");
    expect(foldKey("  A5   Journal ")).toBe("a5 journal");
  });

  it("should order digits before AZ letters then other characters", () => {
    expect(azCompare("2", "a")).toBeLessThan(0);
    expect(azCompare("ç", "d")).toBeLessThan(0);
    expect(azCompare("ə", "f")).toBeLessThan(0);
    expect(azCompare("ı", "i")).toBeLessThan(0);
    expect(azCompare("q", "l")).toBeLessThan(0);
    expect(azCompare("s", "ş")).toBeLessThan(0);
    expect(azCompare("u", "ü")).toBeLessThan(0);
    expect(azCompare("z", "1")).toBeGreaterThan(0);
    expect(azCompare("a", "a")).toBe(0);
  });

  it("should sort a list with AZ alphabet", () => {
    const list = ["Ş", "A", "Ə", "Ç", "Z", "1", "I"];
    expect([...list].sort(azCompare)).toEqual(["1", "A", "Ç", "Ə", "I", "Ş", "Z"]);
  });
});
