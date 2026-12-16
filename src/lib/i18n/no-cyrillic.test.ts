import { describe, expect, it } from "vitest";
import { az } from "./az";

const cyrillic = /[\u0400-\u04FF\u0500-\u052F]/;

describe("no-cyrillic", () => {
  it("should have no Cyrillic characters in Azerbaijani dictionary", () => {
    for (const [key, value] of Object.entries(az)) {
      expect(cyrillic.test(value), `Cyrillic in az.${key}`).toBe(false);
    }
  });

  it("should have no Cyrillic characters in source files outside dictionaries and tests", () => {
    const modules = import.meta.glob("../../**/*.{ts,svelte}", {
      query: "?raw",
      import: "default",
      eager: true,
    }) as Record<string, string>;
    for (const [path, raw] of Object.entries(modules)) {
      if (
        path.startsWith("./") ||
        path.includes("/i18n/") ||
        path.endsWith(".test.ts")
      ) {
        continue;
      }
      const withoutComments = raw
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .replace(/<!--[\s\S]*?-->/g, "")
        .replace(/\/\/.*$/gm, "");
      expect(cyrillic.test(withoutComments), `Cyrillic in ${path}`).toBe(false);
    }
  });
});
