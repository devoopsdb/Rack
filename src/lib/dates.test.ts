import { describe, expect, it } from "vitest";
import {
  combineDateTime,
  formatDisplayDate,
  formatIssuedDisplay,
  formatTimeHm,
  isPastLocalIso,
  isValidDateIso,
  isValidLocalIso,
  maskTimeDigits,
  parseDisplayDate,
  parseTimeHm,
  splitIssued,
  toLocalDateIso,
  toLocalIso,
} from "./dates";

describe("dates", () => {
  it("should parse real calendar dates including leap years", () => {
    expect(parseDisplayDate("29.02.2024")).toBe("2024-02-29");
    expect(parseDisplayDate("29.02.2025")).toBeNull();
    expect(parseDisplayDate("31.02.2024")).toBeNull();
    expect(parseDisplayDate("31.04.2024")).toBeNull();
    expect(parseDisplayDate("1.2.2024")).toBeNull();
    expect(isValidDateIso("2024-02-29")).toBe(true);
    expect(isValidDateIso("2025-02-29")).toBe(false);
  });

  it("should format display date and time", () => {
    expect(formatDisplayDate("2026-12-16T14:05:30")).toBe("16.12.2026");
    expect(formatTimeHm("2026-12-16T14:05:30")).toBe("14:05");
    expect(splitIssued("2026-12-16T14:05:30")).toEqual({ date: "16.12.2026", time: "14:05" });
    expect(formatIssuedDisplay("2026-12-16T14:05:30")).toBe("16.12.2026 14:05");
    expect(formatDisplayDate("bad")).toBe("");
  });

  it("should mask and parse 24-hour times strictly", () => {
    expect(maskTimeDigits("09:15")).toBe("09:15");
    expect(maskTimeDigits("915")).toBe("91:5");
    expect(maskTimeDigits("0915")).toBe("09:15");
    expect(parseTimeHm("09:15")).toBe("09:15");
    expect(parseTimeHm("23:59")).toBe("23:59");
    expect(parseTimeHm("24:00")).toBeNull();
    expect(parseTimeHm("12:60")).toBeNull();
    expect(parseTimeHm("9:15")).toBeNull();
  });

  it("should combine date and time and reject malformed timestamps", () => {
    expect(combineDateTime("2026-12-16", "14:05")).toBe("2026-12-16T14:05:00");
    expect(combineDateTime("2026-02-30", "14:05")).toBeNull();
    expect(combineDateTime("2026-12-16", "24:00")).toBeNull();
    expect(isValidLocalIso("2026-12-16T14:05:30")).toBe(true);
    expect(isValidLocalIso("2026-12-16T14:05:60")).toBe(false);
    expect(isValidLocalIso("2026-12-16 14:05:30")).toBe(false);
  });

  it("should determine past timestamps against local now", () => {
    expect(isPastLocalIso("2020-01-01T00:00:00")).toBe(true);
    expect(isPastLocalIso("2999-01-01T00:00:00")).toBe(false);
    const now = new Date();
    expect(toLocalIso(now)).toContain(toLocalDateIso(now));
  });
});
