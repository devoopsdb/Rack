import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ReportPayload, StockItem, StockListResponse } from "../api/types";
import { setLocale } from "../i18n/index.svelte";
import DictionariesView from "./DictionariesView.svelte";
import JournalView from "./JournalView.svelte";
import ReportsView from "./ReportsView.svelte";
import StockView from "./StockView.svelte";

const invokeMock = vi.hoisted(() =>
  vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
);

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => false,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
  save: vi.fn(async () => null),
}));
vi.mock("chart.js", () => ({
  Chart: class {
    static register() {}
    constructor(
      _canvas: unknown,
      config: { data: { datasets: Array<{ label?: string }> } },
    ) {
      chartConfigs.push(config);
    }
    destroy() {}
  },
  registerables: [],
}));

const chartConfigs = vi.hoisted(
  () => [] as Array<{ data: { datasets: Array<{ label?: string }> } }>,
);

afterEach(() => cleanup());
beforeEach(() => {
  invokeMock.mockReset();
  chartConfigs.length = 0;
  setLocale("en");
});

function makeItem(overrides: Partial<StockItem> = {}): StockItem {
  return {
    id: 1,
    name: "A5 Journal",
    category_id: 1,
    category_name: "Journals",
    image_file: null,
    current_balance: 10,
    status: "in_stock",
    created_at: "2026-12-01T10:00:00",
    updated_at: "2026-12-01T10:00:00",
    last_supplier_name: null,
    last_supplier_phone: null,
    ...overrides,
  };
}

function makeStockResponse(overrides: Partial<StockListResponse> = {}): StockListResponse {
  const items = overrides.items ?? [
    makeItem(),
    makeItem({
      id: 2,
      name: "Poster",
      category_name: "Posters",
      current_balance: 0,
      status: "out",
    }),
  ];
  return {
    items,
    total: items.length,
    summary: {
      item_count: 2,
      total_units: 10,
      low_stock_count: 0,
      out_of_stock_count: 1,
      low_stock_threshold: 5,
    },
    ...overrides,
  };
}

const reportPayload: ReportPayload = {
  kpi: {
    stock_on_hand: 12,
    received_units: 15,
    issued_units: 3,
    operation_count: 2,
    unique_recipients: 1,
    out_of_stock_items: 1,
  },
  top_issued: [
    { name: "A5 Journal", category_name: "Journals", units: 3, operation_count: 1 },
    { name: "Poster", category_name: "Posters", units: 2, operation_count: 2 },
  ],
  top_received: [{ name: "A5 Journal", category_name: "Journals", units: 15, operation_count: 2 }],
  top_recipients: [{ name: "Marketing", units: 3, operation_count: 1 }],
  stock_by_category: [
    { name: "Journals", units: 12, item_count: 1 },
    { name: "Empty", units: 0, item_count: 1 },
  ],
  dynamics_granularity: "day",
  dynamics: [{ key: "2026-12-16", label: "16.12", received_units: 15, issued_units: 3 }],
  weekday_activity: Array.from({ length: 7 }, (_, i) => ({ label: `D${i}`, units: i === 0 ? 3 : 0 })),
  hour_activity: Array.from({ length: 24 }, (_, i) => ({
    label: String(i).padStart(2, "0"),
    units: i === 14 ? 3 : 0,
  })),
};

describe("StockView", () => {
  it("should load stock, filter, select and block out-of-stock selection", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        return [{ id: 1, name: "Journals", usage_count: 1, created_at: "" }];
      }
      if (command === "list_stock") {
        const filter = (args?.filter ?? {}) as { status?: string; search?: string };
        if (filter.status === "out") {
          return makeStockResponse({
            items: [makeItem({ id: 2, name: "Poster", current_balance: 0, status: "out" })],
            total: 1,
          });
        }
        return makeStockResponse();
      }
      if (command === "delete_item") {
        return null;
      }
      return null;
    });

    render(StockView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());
    expect(screen.getByText("Item types")).toBeTruthy();
    const outCheckbox = screen.getByLabelText<HTMLInputElement>("Select row Poster");
    expect(outCheckbox.disabled).toBe(true);

    const inCheckbox = screen.getByLabelText<HTMLInputElement>("Select row A5 Journal");
    await fireEvent.click(inCheckbox);
    await waitFor(() => expect(screen.getByText("Selected: 1")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Issue selected (1)" }));
    await waitFor(() => expect(screen.getByRole("dialog")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    const statusOutButtons = screen.getAllByRole("button", { name: "Out of stock" });
    await fireEvent.click(statusOutButtons[0]);
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith(
        "list_stock",
        expect.objectContaining({
          filter: expect.objectContaining({ status: "out" }),
        }),
      ),
    );

    await fireEvent.input(screen.getByLabelText("Search by item or category"), {
      target: { value: "A5" },
    });
    await waitFor(
      () =>
        expect(invokeMock).toHaveBeenCalledWith(
          "list_stock",
          expect.objectContaining({
            filter: expect.objectContaining({ search: "A5" }),
          }),
        ),
      { timeout: 1200 },
    );
  });

  it("should show empty catalog state with add first item", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_dictionary") {
        return [];
      }
      if (command === "list_stock") {
        return makeStockResponse({
          items: [],
          total: 0,
          summary: {
            item_count: 0,
            total_units: 0,
            low_stock_count: 0,
            out_of_stock_count: 0,
            low_stock_threshold: 5,
          },
        });
      }
      return null;
    });
    render(StockView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("No items yet")).toBeTruthy());
    expect(screen.getByRole("button", { name: "Add first item" })).toBeTruthy();
  });

  it("should use plus for replenish and minus for issue row actions", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_dictionary") {
        return [];
      }
      if (command === "list_stock") {
        return makeStockResponse();
      }
      return null;
    });
    render(StockView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());
    const replenish = screen.getByRole("button", { name: "Replenish A5 Journal" });
    const issue = screen.getByRole("button", { name: "Issue A5 Journal" });
    expect(replenish.innerHTML).toContain("M12 5v14M5 12h14");
    expect(issue.innerHTML).toContain("M5 12h14");
    const zeroIssue = screen.getByRole("button", { name: "Issue Poster" }) as HTMLButtonElement;
    expect(zeroIssue.disabled).toBe(true);
    expect(zeroIssue.innerHTML).toContain("M5 12h14");
  });

  it("should show an initial load error with retry instead of the empty catalog", async () => {
    let stockAttempts = 0;
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_dictionary") {
        return [];
      }
      if (command === "list_stock") {
        stockAttempts += 1;
        if (stockAttempts === 1) {
          throw { code: "db_error", message: "Database error" };
        }
        return makeStockResponse();
      }
      return null;
    });
    render(StockView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Couldn't load data")).toBeTruthy());
    expect(screen.queryByText("No items yet")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add first item" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());
    expect(screen.queryByText("Couldn't load data")).toBeNull();
  });

  it("should ignore a stale earlier stock response", async () => {
    const resolvers: Array<(value: unknown) => void> = [];
    let stockCalls = 0;
    invokeMock.mockImplementation((command) => {
      if (command === "list_dictionary") {
        return Promise.resolve([]);
      }
      if (command === "list_stock") {
        stockCalls += 1;
        if (stockCalls === 1) {
          return Promise.resolve(makeStockResponse());
        }
        return new Promise((resolve) => {
          resolvers.push(resolve);
        });
      }
      return Promise.resolve(null);
    });
    render(StockView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());

    await fireEvent.click(screen.getAllByRole("button", { name: "Out of stock" })[0]);
    await waitFor(() => expect(resolvers).toHaveLength(1));
    await fireEvent.click(screen.getAllByRole("button", { name: "Low stock" })[0]);
    await waitFor(() => expect(resolvers).toHaveLength(2));

    resolvers[1](
      makeStockResponse({ items: [makeItem({ id: 9, name: "Fresh Item" })], total: 1 }),
    );
    await waitFor(() => expect(screen.getByText("Fresh Item")).toBeTruthy());
    resolvers[0](
      makeStockResponse({ items: [makeItem({ id: 8, name: "Stale Item" })], total: 1 }),
    );
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByText("Stale Item")).toBeNull();
    expect(screen.getByText("Fresh Item")).toBeTruthy();
  });
});

describe("JournalView", () => {
  const baseOp = {
    id: 1,
    kind: "inflow" as const,
    occurred_at: "2026-12-16T14:05:30",
    recipient_name: null,
    recipient_position: null,
    recipient_phone: null,
    note: null,
    lines: [
      {
        item_id: 1,
        item_name: "A5 Journal",
        category_name: "Journals",
        quantity: 5,
        supplier_name: "PaperCo",
        supplier_phone: "+994 50 123 45 67",
      },
    ],
    total_quantity: 5,
    created_at: "2026-12-16T14:05:30",
  };
  const outflow = {
    id: 2,
    kind: "outflow" as const,
    occurred_at: "2026-12-15T09:15:00",
    recipient_name: "Marketing",
    recipient_position: "Manager",
    recipient_phone: "+994 55 987 65 43",
    note: "event",
    lines: [
      {
        item_id: 1,
        item_name: "A5 Journal",
        category_name: "Journals",
        quantity: 3,
        supplier_name: null,
        supplier_phone: null,
      },
    ],
    total_quantity: 3,
    created_at: "2026-12-15T09:15:00",
  };

  it("should display operations, paginate and filter without edit/delete actions", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command !== "list_operations") {
        return [];
      }
      const filter = (args?.filter ?? {}) as { offset?: number; kind?: string };
      if (filter.kind === "outflow") {
        return { items: [outflow], total: 1 };
      }
      if (filter.offset === 2) {
        return { items: [{ ...outflow, id: 3, recipient_name: "Sales" }], total: 3 };
      }
      return { items: [baseOp, outflow], total: 3 };
    });

    const { container } = render(JournalView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("16.12.2026")).toBeTruthy());
    expect(container.querySelector(".type-badge.type-inflow")).toBeTruthy();
    expect(container.querySelector(".type-badge.type-outflow")).toBeTruthy();
    expect(screen.getByText("14:05")).toBeTruthy();
    expect(screen.getByText("A5 Journal × 5")).toBeTruthy();
    expect(screen.getByText(/PaperCo/)).toBeTruthy();
    expect(screen.getByText(/\+994 50 123 45 67/)).toBeTruthy();
    expect(screen.getByText("Marketing")).toBeTruthy();
    expect(screen.getByText("Manager")).toBeTruthy();
    expect(screen.getByText(/\+994 55 987 65 43/)).toBeTruthy();
    expect(screen.getByText("+5")).toBeTruthy();
    expect(screen.getByText("−3")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /delete/i })).toBeNull();
    expect(screen.queryByRole("button", { name: /edit/i })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Show more" }));
    await waitFor(() => expect(screen.getByText("Sales")).toBeTruthy());
    expect(invokeMock).toHaveBeenCalledWith(
      "list_operations",
      expect.objectContaining({
        filter: expect.objectContaining({ offset: 2, limit: 100 }),
      }),
    );

    await fireEvent.click(screen.getByRole("button", { name: "Outflow" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith(
        "list_operations",
        expect.objectContaining({
          filter: expect.objectContaining({ kind: "outflow" }),
        }),
      ),
    );
  });

  it("should cancel an operation after confirmation and reload the journal", async () => {
    let items = [baseOp, outflow];
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_operations") {
        return { items: [...items], total: items.length };
      }
      if (command === "cancel_operation") {
        const id = (args as { id: number }).id;
        items = items.filter((op) => op.id !== id);
        return null;
      }
      return null;
    });
    const onnotify = vi.fn();
    render(JournalView, { props: { active: true, onnotify } });
    await waitFor(() => expect(screen.getByText("Marketing")).toBeTruthy());

    await fireEvent.click(screen.getByRole("button", { name: "Cancel operation #2" }));
    await waitFor(() => expect(screen.getByText("Cancel operation?")).toBeTruthy());
    expect(screen.getByText(/deleted from the journal/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(invokeMock).not.toHaveBeenCalledWith("cancel_operation", expect.anything());
    expect(screen.getByText("Marketing")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Cancel operation #2" }));
    await waitFor(() => expect(screen.getByText("Cancel operation?")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Cancel operation" }));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("cancel_operation", { id: 2 }));
    await waitFor(() => expect(screen.queryByText("Marketing")).toBeNull());
    expect(onnotify).toHaveBeenCalledWith("Operation cancelled", "success");
    expect(
      invokeMock.mock.calls.some(
        ([command, args]) =>
          command === "list_operations" &&
          ((args as { filter?: { offset?: number } } | undefined)?.filter?.offset === 0),
      ),
    ).toBe(true);
    expect(screen.queryByText("Cancelled")).toBeNull();
  });

  it("should keep an operation active when cancellation fails", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_operations") {
        return { items: [baseOp], total: 1 };
      }
      if (command === "cancel_operation") {
        throw { code: "insufficient_stock", message: "Insufficient stock to cancel this inflow" };
      }
      return null;
    });
    const onnotify = vi.fn();
    render(JournalView, { props: { active: true, onnotify } });
    await waitFor(() => expect(screen.getByText("A5 Journal × 5")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Cancel operation #1" }));
    await waitFor(() => expect(screen.getByText("Cancel operation?")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Cancel operation" }));
    await waitFor(() =>
      expect(onnotify).toHaveBeenCalledWith("Insufficient stock to cancel this inflow", "error"),
    );
    expect(screen.getByText("A5 Journal × 5")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Cancel operation #1" })).toBeTruthy();
    expect(screen.queryByText("Cancelled")).toBeNull();
  });

  it("should block queries with invalid date range", async () => {
    invokeMock.mockResolvedValue({ items: [], total: 0 });
    render(JournalView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(invokeMock).toHaveBeenCalled());
    const fromInput = screen.getByLabelText("From");
    const toInput = screen.getByLabelText("To");
    await fireEvent.input(fromInput, { target: { value: "20.12.2026" } });
    await waitFor(() => expect(invokeMock.mock.calls.length).toBe(2));
    const callsBefore = invokeMock.mock.calls.length;
    await fireEvent.input(toInput, { target: { value: "10.12.2026" } });
    await waitFor(() => expect(screen.getByText("Start date cannot be after end date")).toBeTruthy());
    expect(invokeMock.mock.calls.length).toBe(callsBefore);
  });

  it("should show an initial load error with retry instead of the empty journal", async () => {
    let attempts = 0;
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_operations") {
        attempts += 1;
        if (attempts === 1) {
          throw { code: "db_error", message: "Database error" };
        }
        return { items: [baseOp], total: 1 };
      }
      return null;
    });
    render(JournalView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Couldn't load data")).toBeTruthy());
    expect(screen.queryByText("No operations yet")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(screen.getByText("A5 Journal × 5")).toBeTruthy());
    expect(screen.queryByText("Couldn't load data")).toBeNull();
  });

  it("should debounce recipient filter queries", async () => {
    invokeMock.mockResolvedValue({ items: [], total: 0 });
    render(JournalView, { props: { active: true, onnotify: vi.fn() } });
    const listCalls = () =>
      invokeMock.mock.calls.filter(([command]) => command === "list_operations").length;
    await waitFor(() => expect(listCalls()).toBe(1));
    const recipient = screen.getByLabelText("Filter by recipient");
    await fireEvent.input(recipient, { target: { value: "M" } });
    await fireEvent.input(recipient, { target: { value: "Ma" } });
    await fireEvent.input(recipient, { target: { value: "Mar" } });
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(listCalls()).toBe(1);
    await waitFor(
      () =>
        expect(invokeMock).toHaveBeenCalledWith("list_operations", {
          filter: expect.objectContaining({ recipient: "Mar" }),
        }),
      { timeout: 1200 },
    );
    expect(listCalls()).toBe(2);
  });
});

describe("ReportsView", () => {
  it("should show KPIs, re-query on period, validate custom range and open details", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "get_report") {
        return reportPayload;
      }
      return null;
    });
    const onrangereported = vi.fn();
    render(ReportsView, { props: { active: true, onrangeinvalid: vi.fn(), onrangereported } });
    await waitFor(() => expect(screen.getByText("Stock on hand, pcs")).toBeTruthy());
    expect(screen.getByText("Received for period, pcs")).toBeTruthy();
    expect(screen.getByText("Out of stock now")).toBeTruthy();
    expect(screen.getByText("Top issued items")).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("get_report", { range: { kind: "all_time" } });
    expect(onrangereported).toHaveBeenLastCalledWith({ kind: "all_time" });

    await fireEvent.click(screen.getByRole("button", { name: "Today" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("get_report", { range: { kind: "today" } }),
    );

    await fireEvent.click(screen.getByRole("button", { name: "Custom period" }));
    await waitFor(() => expect(screen.getByText("Choose valid dates with start on or before end")).toBeTruthy());
    expect(screen.getByText(/Showing a report for a different period/)).toBeTruthy();

    await fireEvent.input(screen.getByLabelText("From"), { target: { value: "01.12.2026" } });
    await fireEvent.input(screen.getByLabelText("To"), { target: { value: "02.12.2026" } });
    await waitFor(
      () =>
        expect(invokeMock).toHaveBeenCalledWith("get_report", {
          range: { kind: "custom", from_date: "2026-12-01", to_date: "2026-12-02" },
        }),
      { timeout: 1500 },
    );

    const calls = invokeMock.mock.calls.length;
    const issuesButtons = screen.getAllByRole("button", { name: "Issues" });
    await fireEvent.click(issuesButtons[0]);
    expect(invokeMock.mock.calls.length).toBe(calls);

    const showAll = screen.getAllByRole("button", { name: /Show all/ });
    await fireEvent.click(showAll[0]);
    await waitFor(() => expect(screen.getByRole("dialog")).toBeTruthy());
    expect(screen.getByText("Poster")).toBeTruthy();
  });

  it("should use full ranking data in chart aria summaries", async () => {
    const many = Array.from({ length: 12 }, (_, index) => ({
      name: `Item ${String(index).padStart(2, "0")}`,
      category_name: "Journals",
      units: 100 - index,
      operation_count: 1,
    }));
    invokeMock.mockResolvedValue({ ...reportPayload, top_issued: many });
    render(ReportsView, { props: { active: true, onrangeinvalid: vi.fn(), onrangereported: vi.fn() } });
    await waitFor(() =>
      expect(
        screen.getByRole("img", {
          name: "Top issued items: 12 positions, leading Item 00",
        }),
      ).toBeTruthy(),
    );
  });

  it("should pass localized chart labels and update them on locale change", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "get_report") {
        return reportPayload;
      }
      return null;
    });
    const labels = () =>
      chartConfigs.flatMap((config) =>
        config.data.datasets.map((dataset) => dataset.label).filter(Boolean),
      );
    render(ReportsView, { props: { active: true, onrangeinvalid: vi.fn(), onrangereported: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Stock on hand, pcs")).toBeTruthy());
    await waitFor(() => expect(chartConfigs.length).toBeGreaterThan(0));
    expect(labels()).toContain("Units");
    expect(labels()).toContain("Received");
    expect(labels()).toContain("Issued");
    expect(labels()).not.toContain("units");
    expect(labels()).not.toContain("issues");

    await fireEvent.click(screen.getAllByRole("button", { name: "Issues" })[0]);
    await waitFor(() => expect(labels()).toContain("Issues"));
    expect(labels()).not.toContain("issues");

    chartConfigs.length = 0;
    setLocale("ru");
    await waitFor(() => expect(labels()).toContain("Единицы"));
    await waitFor(() => expect(labels()).toContain("Поступления"));
    expect(labels()).toContain("Выдачи");
    expect(labels()).not.toContain("Units");
    expect(labels()).not.toContain("Received");
  });
});

describe("DictionariesView", () => {
  it("should show preview, show-all modal, rename and guarded delete error", async () => {
    const categories = Array.from({ length: 7 }, (_, index) => ({
      id: index + 1,
      name: `Cat ${index + 1}`,
      usage_count: index === 0 ? 2 : 0,
      created_at: "2026-12-01T10:00:00",
    }));
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        return args?.kind === "category"
          ? categories
          : [{ id: 1, name: "Marketing", usage_count: 1, created_at: "" }];
      }
      if (command === "rename_dictionary_entry") {
        return { ...categories[0], name: "Renamed" };
      }
      if (command === "delete_dictionary_entry") {
        throw { code: "category_in_use", message: "Category is in use" };
      }
      return null;
    });
    const onnotify = vi.fn();
    render(DictionariesView, { props: { active: true, onnotify } });
    await waitFor(() => expect(screen.getByText("Cat 1")).toBeTruthy());
    expect(screen.queryByText("Cat 6")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Show all" }));
    await waitFor(() => expect(screen.getByRole("dialog")).toBeTruthy());
    expect(screen.getByText("Cat 7")).toBeTruthy();
    await fireEvent.input(screen.getByLabelText("Search in list"), {
      target: { value: "Cat 6" },
    });
    await waitFor(() => expect(screen.getByText("Cat 6")).toBeTruthy());
    expect(screen.queryByText("Cat 7")).toBeNull();
    const modalRename = screen.getAllByRole("button", { name: "Rename entry Cat 1" });
    await fireEvent.click(modalRename[modalRename.length - 1]);
    const inlineInput = screen.getByLabelText("Name");
    await fireEvent.keyDown(inlineInput, { key: "Escape" });
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.queryByLabelText("Name")).toBeNull();
    await fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    const renameButton = screen.getByRole("button", { name: "Rename entry Cat 1" });
    await fireEvent.click(renameButton);
    const input = screen.getByLabelText<HTMLInputElement>("Name");
    await fireEvent.input(input, { target: { value: "Renamed" } });
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("rename_dictionary_entry", {
        kind: "category",
        id: 1,
        name: "Renamed",
      }),
    );
    await waitFor(() =>
      expect(onnotify).toHaveBeenCalledWith("Entry renamed", "success"),
    );

    await fireEvent.click(screen.getByRole("button", { name: "Delete entry Cat 1" }));
    await waitFor(() => expect(screen.getByRole("dialog")).toBeTruthy());
    const deleteButtons = screen.getAllByRole("button", { name: "Delete" });
    await fireEvent.click(deleteButtons[deleteButtons.length - 1]);
    await waitFor(() => expect(onnotify).toHaveBeenCalledWith("Category is in use", "error"));
  });

  it("should use one card with a labeled segmented control and no redundant copy", async () => {
    const categories = Array.from({ length: 7 }, (_, index) => ({
      id: index + 1,
      name: `Cat ${index + 1}`,
      usage_count: 0,
      created_at: "2026-12-01T10:00:00",
    }));
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        return args?.kind === "category"
          ? categories
          : [{ id: 1, name: "Marketing", usage_count: 1, created_at: "" }];
      }
      return null;
    });
    render(DictionariesView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Cat 1")).toBeTruthy());
    expect(document.querySelectorAll(".dictionary-panel")).toHaveLength(1);
    const group = screen.getByRole("group", { name: "Dictionaries" });
    expect(group).toBeTruthy();
    const categoryButton = screen.getByRole("button", { name: "Categories" });
    const recipientButton = screen.getByRole("button", { name: "Recipients" });
    expect(categoryButton.getAttribute("aria-pressed")).toBe("true");
    expect(recipientButton.getAttribute("aria-pressed")).toBe("false");
    expect(screen.queryByText(/Only an unused category can be deleted/)).toBeNull();
    expect(screen.queryByText(/Filled when an item is saved/)).toBeNull();
    expect(screen.queryByText(/\d+ entries/)).toBeNull();
    await fireEvent.click(recipientButton);
    await waitFor(() => expect(recipientButton.getAttribute("aria-pressed")).toBe("true"));
    expect(categoryButton.getAttribute("aria-pressed")).toBe("false");
    expect(screen.getByText("Marketing")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Show all" })).toBeNull();
    await fireEvent.click(categoryButton);
    await waitFor(() => expect(screen.getByRole("button", { name: "Show all" })).toBeTruthy());
  });

  it("should discard in-progress rename when switching dictionary", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        return args?.kind === "category"
          ? [{ id: 1, name: "Cat 1", usage_count: 1, created_at: "" }]
          : [{ id: 2, name: "Marketing", usage_count: 1, created_at: "" }];
      }
      return null;
    });
    render(DictionariesView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Cat 1")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Rename entry Cat 1" }));
    await waitFor(() => expect(screen.getByLabelText("Name")).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Recipients" }));
    await waitFor(() => expect(screen.getByText("Marketing")).toBeTruthy());
    expect(screen.queryByLabelText("Name")).toBeNull();
  });

  it("should show illustration and title only for an empty dictionary", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        return args?.kind === "category"
          ? []
          : [{ id: 1, name: "Marketing", usage_count: 1, created_at: "" }];
      }
      return null;
    });
    render(DictionariesView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("No entries yet")).toBeTruthy());
    const panel = document.querySelector(".dictionary-panel");
    expect(panel?.querySelector(".empty-illustration")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Show all" })).toBeNull();
    expect(screen.queryByText(/Usage count:/)).toBeNull();
    expect(screen.queryByText(/Filled when/)).toBeNull();
  });

  it("should render items read-only and show recipient and supplier metadata columns", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "list_dictionary") {
        if (args?.kind === "item") {
          return [
            {
              id: 1,
              name: "A5 Journal",
              usage_count: 2,
              created_at: "",
              category_name: "Journals",
              position: null,
              contact_phone: null,
            },
          ];
        }
        if (args?.kind === "recipient") {
          return [
            {
              id: 2,
              name: "Marketing",
              usage_count: 1,
              created_at: "",
              category_name: null,
              position: "Manager",
              contact_phone: "+994 55 987 65 43",
            },
          ];
        }
        if (args?.kind === "supplier") {
          return [
            {
              id: 3,
              name: "PaperCo",
              usage_count: 1,
              created_at: "",
              category_name: null,
              position: null,
              contact_phone: "+994 50 123 45 67",
            },
          ];
        }
        return [];
      }
      return null;
    });
    render(DictionariesView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByRole("button", { name: "Items" })).toBeTruthy());
    await fireEvent.click(screen.getByRole("button", { name: "Items" }));
    await waitFor(() => expect(screen.getByText("A5 Journal")).toBeTruthy());
    expect(screen.getByText("Category")).toBeTruthy();
    expect(screen.getByText("Journals")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Rename entry A5 Journal" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Delete entry A5 Journal" })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Recipients" }));
    await waitFor(() => expect(screen.getByText("Marketing")).toBeTruthy());
    expect(screen.getByText("Position")).toBeTruthy();
    expect(screen.getByText("Manager")).toBeTruthy();
    expect(screen.getByText("+994 55 987 65 43")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Suppliers" }));
    await waitFor(() => expect(screen.getByText("PaperCo")).toBeTruthy());
    expect(screen.getByText("Phone")).toBeTruthy();
    expect(screen.getByText("+994 50 123 45 67")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Rename entry PaperCo" })).toBeTruthy();
  });

  it("should show an initial load error with retry instead of the empty dictionary", async () => {
    let attempts = 0;
    invokeMock.mockImplementation(async (command) => {
      if (command === "list_dictionary") {
        attempts += 1;
        if (attempts === 1) {
          throw { code: "db_error", message: "Database error" };
        }
        return [
          {
            id: 1,
            name: "Marketing",
            usage_count: 1,
            created_at: "",
            category_name: null,
            position: null,
            contact_phone: null,
          },
        ];
      }
      return null;
    });
    render(DictionariesView, { props: { active: true, onnotify: vi.fn() } });
    await waitFor(() => expect(screen.getByText("Couldn't load data")).toBeTruthy());
    expect(screen.queryByText("No entries yet")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(screen.getByText("Marketing")).toBeTruthy());
    expect(screen.queryByText("Couldn't load data")).toBeNull();
  });
});
