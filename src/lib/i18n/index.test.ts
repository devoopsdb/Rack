import { describe, expect, it } from "vitest";
import { az } from "./az";
import { ru } from "./ru";
import { en } from "./en";
import { formatNumber, getLocale, plural, setLocale, t } from "./index.svelte";

describe("i18n", () => {
  it("should have identical key sets across locales", () => {
    const azKeys = Object.keys(az).sort();
    expect(Object.keys(ru).sort()).toEqual(azKeys);
    expect(Object.keys(en).sort()).toEqual(azKeys);
    for (const key of azKeys) {
      expect(ru[key as keyof typeof ru].trim().length).toBeGreaterThan(0);
      expect(en[key as keyof typeof en].trim().length).toBeGreaterThan(0);
    }
  });

  it("should remove obsolete duplicated-copy keys from all locales", () => {
    const obsolete = [
      "itemModalSectionItem",
      "itemModalSectionSupply",
      "itemModalSectionStock",
      "itemModalCategoryHint",
      "itemModalExistingItemHint",
      "itemModalNamePlaceholder",
      "issueModalSubtitle",
      "issueModalSectionItems",
      "issueModalSectionRecipient",
      "fieldNotePlaceholder",
    ];
    for (const key of obsolete) {
      expect(Object.prototype.hasOwnProperty.call(az, key), `az.${key}`).toBe(false);
      expect(Object.prototype.hasOwnProperty.call(ru, key), `ru.${key}`).toBe(false);
      expect(Object.prototype.hasOwnProperty.call(en, key), `en.${key}`).toBe(false);
    }
  });

  it("should switch locale and update document lang", () => {
    setLocale("ru");
    expect(getLocale()).toBe("ru");
    expect(document.documentElement.lang).toBe("ru");
    expect(t("navStock")).toBe("Остатки");
    setLocale("en");
    expect(t("navStock")).toBe("Stock");
    setLocale("az");
    expect(t("navStock")).toBe("Qalıqlar");
  });

  it("should interpolate placeholders and keep unknown ones", () => {
    setLocale("en");
    expect(t("stockSubtitle", { filtered: 2, total: 5, units: 10 })).toBe(
      "2 of 5 items · 10 units",
    );
    expect(t("stockSelected", { count: 3, missing: "x" })).toBe("Selected: 3");
  });

  it("should apply exact plural mapping per language", () => {
    const forms = { one: "one", few: "few", many: "many" };
    setLocale("az");
    expect([1, 2, 5].map((n) => plural(n, forms))).toEqual(["many", "many", "many"]);
    setLocale("en");
    expect([1, 2, 5].map((n) => plural(n, forms))).toEqual(["one", "many", "many"]);
    setLocale("ru");
    expect([1, 2, 5, 11, 12, 21].map((n) => plural(n, forms))).toEqual([
      "one",
      "few",
      "many",
      "many",
      "many",
      "one",
    ]);
  });

  it("should format numbers with locale separators", () => {
    setLocale("en");
    expect(formatNumber(1234)).toBe("1,234");
    setLocale("ru");
    expect(formatNumber(1234)).toBe("1\u00A0234");
    setLocale("az");
    expect(formatNumber(1234)).toBe(new Intl.NumberFormat("az-AZ").format(1234));
  });
});
