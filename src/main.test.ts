import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/svelte";

const invokeMock = vi.hoisted(() =>
  vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
);

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => false,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: vi.fn(async () => null),
}));
vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: vi.fn(),
}));
vi.mock("chart.js", () => ({
  Chart: class {
    static register() {}
    destroy() {}
  },
  registerables: [],
}));

describe("main", () => {
  beforeEach(() => {
    vi.resetModules();
    document.body.innerHTML =
      '<div id="app"><div id="splash" role="status" aria-label="Loading">Rack</div></div>';
    document.documentElement.lang = "az";
    invokeMock.mockReset();
  });

  afterEach(() => {
    cleanup();
    document.body.innerHTML = "";
  });

  it("should keep splash until saved locale is applied before first render", async () => {
    let resolveSettings: (value: unknown) => void = () => {};
    const settingsPromise = new Promise((resolve) => {
      resolveSettings = resolve;
    });
    invokeMock.mockImplementation(async (command) => {
      switch (command) {
        case "get_settings":
          return settingsPromise;
        case "list_dictionary":
          return [];
        case "list_stock":
          return {
            items: [],
            total: 0,
            summary: {
              item_count: 0,
              total_units: 0,
              low_stock_count: 0,
              out_of_stock_count: 0,
              low_stock_threshold: 5,
            },
          };
        default:
          return null;
      }
    });

    await import("./main");

    expect(document.getElementById("splash")).not.toBeNull();
    expect(screen.queryByRole("tab")).toBeNull();

    resolveSettings({ language: "ru", settings_state: "ok" });

    await waitFor(() => expect(screen.getByRole("tab", { name: "Остатки" })).toBeTruthy());
    expect(document.getElementById("splash")).toBeNull();
    expect(document.documentElement.lang).toBe("ru");
    expect(invokeMock).not.toHaveBeenCalledWith("set_language", expect.anything());
  });
});
