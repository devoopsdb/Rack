import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";

const invokeMock = vi.hoisted(() =>
  vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
);
const saveMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => false,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: saveMock,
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

import App from "./App.svelte";
import { setLocale } from "./lib/i18n/index.svelte";

afterEach(() => cleanup());
beforeEach(() => {
  invokeMock.mockReset();
  saveMock.mockReset();
  setLocale("en");
  document.documentElement.lang = "en";
  const stock = {
    items: [
      {
        id: 1,
        name: "A5 Journal",
        category_id: 1,
        category_name: "Journals",
        image_file: null,
        current_balance: 10,
        status: "in_stock",
        created_at: "2026-12-01T10:00:00",
        updated_at: "2026-12-01T10:00:00",
      },
    ],
    total: 1,
    summary: {
      item_count: 1,
      total_units: 10,
      low_stock_count: 0,
      out_of_stock_count: 0,
      low_stock_threshold: 5,
    },
  };
  invokeMock.mockImplementation(async (command, args) => {
    switch (command) {
      case "list_dictionary":
        return [];
      case "list_stock":
        return stock;
      case "list_operations":
        return { items: [], total: 0 };
      case "get_report":
        return {
          kpi: {
            stock_on_hand: 10,
            received_units: 0,
            issued_units: 0,
            operation_count: 0,
            unique_recipients: 0,
            out_of_stock_items: 0,
          },
          top_issued: [],
          top_received: [],
          top_recipients: [],
          stock_by_category: [],
          dynamics_granularity: "day",
          dynamics: [],
          weekday_activity: [],
          hour_activity: [],
        };
      case "export_excel":
        return { file_path: "C:/out.xlsx", item_rows: 1, operation_rows: 0 };
      case "set_language":
        return { language: args?.language, settings_state: "ok" };
      default:
        return null;
    }
  });
});

describe("App", () => {
  it("should switch tabs keeping panels mounted and export with cancel/confirm", async () => {
    saveMock.mockResolvedValueOnce(null).mockResolvedValueOnce("C:/out.xlsx");
    render(App);
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());
    expect(screen.getByRole("tab", { name: "Stock" }).getAttribute("aria-selected")).toBe("true");

    await fireEvent.click(screen.getByRole("button", { name: "Export to Excel" }));
    await waitFor(() => expect(saveMock).toHaveBeenCalled());
    expect(saveMock.mock.calls[0][0]).toEqual(
      expect.objectContaining({
        defaultPath: expect.stringMatching(/^rack_hesabat_\d{4}-\d{2}-\d{2}\.xlsx$/),
        filters: [{ name: "Excel", extensions: ["xlsx"] }],
      }),
    );
    expect(invokeMock).not.toHaveBeenCalledWith("export_excel", expect.anything());

    await fireEvent.click(screen.getByRole("button", { name: "Export to Excel" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("export_excel", {
        range: { kind: "all_time" },
        filePath: "C:/out.xlsx",
      }),
    );
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("C:/out.xlsx"));

    await fireEvent.click(screen.getByRole("tab", { name: "Journal" }));
    expect(screen.getByRole("tab", { name: "Journal" }).getAttribute("aria-selected")).toBe("true");
    expect(screen.getByText("A5 Journal")).toBeTruthy();

    await fireEvent.click(screen.getByRole("tab", { name: "Reports" }));
    await waitFor(() => expect(screen.getByText("Stock on hand, pcs")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Today" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("get_report", { range: { kind: "today" } }),
    );
    saveMock.mockResolvedValueOnce("C:/report.xlsx");
    await fireEvent.click(screen.getByRole("button", { name: "Export to Excel" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("export_excel", {
        range: { kind: "today" },
        filePath: "C:/report.xlsx",
      }),
    );
  });

  it("should persist language before switching local locale", async () => {
    const order: string[] = [];
    invokeMock.mockImplementation(async (command) => {
      if (command === "set_language") {
        order.push("set_language");
        return { language: "ru", settings_state: "ok" };
      }
      if (command === "list_dictionary") {
        return [];
      }
      if (command === "list_stock") {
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
      }
      return null;
    });
    render(App);
    await waitFor(() => expect(screen.getByText("No items yet")).toBeTruthy());
    await fireEvent.click(screen.getByRole("radio", { name: "RU" }));
    await waitFor(() => expect(document.documentElement.lang).toBe("ru"));
    expect(invokeMock).toHaveBeenCalledWith("set_language", { language: "ru" });
    expect(order).toEqual(["set_language"]);
    expect(screen.getByRole("tab", { name: "Остатки" })).toBeTruthy();
  });

  it("should follow locale changes applied after mount", async () => {
    render(App);
    await waitFor(() => expect(screen.getByRole("tab", { name: "Stock" })).toBeTruthy());
    expect(screen.getByRole("radio", { name: "EN" }).getAttribute("aria-checked")).toBe("true");

    setLocale("ru");

    await waitFor(() => expect(screen.getByRole("tab", { name: "Остатки" })).toBeTruthy());
    expect(screen.getByRole("radio", { name: "RU" }).getAttribute("aria-checked")).toBe("true");
  });
});
