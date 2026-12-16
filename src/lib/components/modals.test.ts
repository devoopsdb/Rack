import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { open } from "@tauri-apps/plugin-dialog";
import type { StockItem } from "../api/types";
import { colorForName } from "../chart";
import { setLocale } from "../i18n/index.svelte";
import IssueModal from "./IssueModal.svelte";
import ItemModal from "./ItemModal.svelte";
import ReplenishModal from "./ReplenishModal.svelte";

const invokeMock = vi.hoisted(() =>
  vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>(),
);

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => false,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => null),
}));

afterEach(() => cleanup());
beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (command) => {
    if (command.startsWith("search_")) {
      return [];
    }
    return {};
  });
  setLocale("en");
});

const item: StockItem = {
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
};

async function waitEnabled(name: string) {
  await waitFor(
    () => {
      const button = screen.getByRole("button", { name }) as HTMLButtonElement;
      expect(button.disabled).toBe(false);
    },
    { timeout: 1500 },
  );
}

describe("ItemModal", () => {
  it("should focus the name field and allow replacing a chosen image in create mode", async () => {
    vi.mocked(open).mockResolvedValueOnce("C:/tmp/pic.png");
    invokeMock.mockImplementation(async (command) => {
      if (command === "preview_image") {
        return "data:image/png;base64,AA==";
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return null;
    });
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved: vi.fn() },
    });
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByLabelText("Name")),
    );
    await fireEvent.click(screen.getByRole("button", { name: "Choose image" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Replace image" })).toBeTruthy(),
    );
    expect(screen.queryByRole("button", { name: "Remove image" })).toBeNull();
  });

  it("should submit create payload with default initial quantity and nullable supplier fields", async () => {
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved },
    });
    await fireEvent.input(screen.getByLabelText("Name"), {
      target: { value: "A5 Journal" },
    });
    await fireEvent.input(screen.getByLabelText("Category"), {
      target: { value: "Journals" },
    });
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: {
          name: "A5 Journal",
          category_name: "Journals",
          initial_quantity: 1,
          image_source_path: null,
          supplier_name: null,
          supplier_phone: null,
        },
      }),
    );
    expect(onsaved).toHaveBeenCalledWith("itemModalAddedToast");
  });

  it("should prefill existing item category and supplier, validate phone and show quantity toast", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "search_items") {
        return [
          {
            id: 1,
            name: "A5 Journal",
            category_id: 1,
            category_name: "Journals",
            current_balance: 10,
            last_supplier_name: "PaperCo",
            last_supplier_phone: "+994 50 123 45 67",
          },
        ];
      }
      if (command === "search_suppliers") {
        return [{ id: 2, name: "PaperCo", contact_phone: "+994 50 123 45 67" }];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved },
    });
    await fireEvent.input(screen.getByLabelText("Name"), {
      target: { value: "a5 journal" },
    });
    await waitFor(() =>
      expect(screen.getByLabelText<HTMLInputElement>("Category").value).toBe("Journals"),
    );
    expect(screen.getByLabelText<HTMLInputElement>("Supplier").value).toBe("PaperCo");
    expect(screen.getByLabelText<HTMLInputElement>("Supplier phone").value).toBe(
      "+994 50 123 45 67",
    );
    expect(screen.getByText("Add quantity")).toBeTruthy();
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: {
          name: "a5 journal",
          category_name: "Journals",
          initial_quantity: 1,
          image_source_path: null,
          supplier_name: "PaperCo",
          supplier_phone: "+994 50 123 45 67",
        },
      }),
    );
    expect(onsaved).toHaveBeenCalledWith("itemModalQuantityAddedToast");
  });

  it("should reject supplier phone without supplier name and ignore supplier at quantity zero", async () => {
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved },
    });
    await fireEvent.input(screen.getByLabelText("Name"), {
      target: { value: "New item" },
    });
    await fireEvent.input(screen.getByLabelText("Category"), {
      target: { value: "Journals" },
    });
    await fireEvent.input(screen.getByLabelText("Supplier phone"), {
      target: { value: "0501234567" },
    });
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(screen.getByText("Enter a supplier name before entering a supplier phone")).toBeTruthy(),
    );
    expect(onsaved).not.toHaveBeenCalled();

    const qtyInput = screen.getByLabelText<HTMLInputElement>("Initial quantity");
    await fireEvent.input(qtyInput, { target: { value: "0" } });
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: {
          name: "New item",
          category_name: "Journals",
          initial_quantity: 0,
          image_source_path: null,
          supplier_name: null,
          supplier_phone: null,
        },
      }),
    );
    expect(onsaved).toHaveBeenCalledWith("itemModalAddedToast");
  });

  it("should hide initial quantity in edit and send remove_image flag", async () => {
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item, onclose: vi.fn(), onsaved },
    });
    expect(screen.getByText("Current stock")).toBeTruthy();
    expect(screen.queryByText("Initial quantity")).toBeNull();
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("update_item", {
        id: 1,
        input: {
          name: "A5 Journal",
          category_name: "Journals",
          image_source_path: null,
          remove_image: false,
        },
      }),
    );
    expect(onsaved).toHaveBeenCalledWith("itemModalSavedToast");
  });

  it("should not overwrite manual category or supplier phone when a delayed exact match resolves", async () => {
    let resolveItems: (value: unknown) => void = () => {};
    const itemsPromise = new Promise((resolve) => {
      resolveItems = resolve;
    });
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_items") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "A5 Journal" ? itemsPromise : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved },
    });
    const name = screen.getByLabelText<HTMLInputElement>("Name");
    const category = screen.getByLabelText<HTMLInputElement>("Category");
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    await fireEvent.input(name, { target: { value: "A5 Journal" } });
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("search_items", { query: "A5 Journal" }),
    );
    await fireEvent.input(category, { target: { value: "Manual Cat" } });
    await fireEvent.input(phone, { target: { value: "0509998877" } });
    resolveItems([
      {
        id: 1,
        name: "A5 Journal",
        category_id: 1,
        category_name: "Journals",
        current_balance: 10,
        last_supplier_name: "PaperCo",
        last_supplier_phone: "+994 50 123 45 67",
      },
    ]);
    await waitFor(() =>
      expect(screen.getByLabelText<HTMLInputElement>("Supplier").value).toBe("PaperCo"),
    );
    expect(category.value).toBe("Manual Cat");
    expect(phone.value).toBe("+994 50 999 88 77");
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: expect.objectContaining({
          name: "A5 Journal",
          category_name: "Manual Cat",
          supplier_name: "PaperCo",
          supplier_phone: "+994 50 999 88 77",
        }),
      }),
    );
  });

  it("should clear clean auto-filled item fields when the name changes", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_items") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        if (query === "A5 Journal") {
          return [
            {
              id: 1,
              name: "A5 Journal",
              category_id: 1,
              category_name: "Journals",
              current_balance: 10,
              last_supplier_name: "PaperCo",
              last_supplier_phone: "+994 50 123 45 67",
            },
          ];
        }
        return [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    const onsaved = vi.fn();
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved },
    });
    const name = screen.getByLabelText<HTMLInputElement>("Name");
    const category = screen.getByLabelText<HTMLInputElement>("Category");
    const supplier = screen.getByLabelText<HTMLInputElement>("Supplier");
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    await fireEvent.input(name, { target: { value: "A5 Journal" } });
    await waitFor(() => expect(category.value).toBe("Journals"));
    expect(supplier.value).toBe("PaperCo");
    expect(phone.value).toBe("+994 50 123 45 67");

    await fireEvent.input(name, { target: { value: "New Flyer" } });
    await waitFor(() => expect(supplier.value).toBe(""));
    expect(category.value).toBe("");
    expect(phone.value).toBe("");

    await fireEvent.input(category, { target: { value: "Flyers" } });
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: expect.objectContaining({
          name: "New Flyer",
          category_name: "Flyers",
          supplier_name: null,
          supplier_phone: null,
        }),
      }),
    );
  });

  it("should send an empty supplier phone when a matched supplier phone is cleared", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_items") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        if (query === "A5 Journal") {
          return [
            {
              id: 1,
              name: "A5 Journal",
              category_id: 1,
              category_name: "Journals",
              current_balance: 10,
              last_supplier_name: "PaperCo",
              last_supplier_phone: "+994 50 123 45 67",
            },
          ];
        }
        return [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved: vi.fn() },
    });
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    await fireEvent.input(screen.getByLabelText("Name"), {
      target: { value: "A5 Journal" },
    });
    await waitFor(() => expect(phone.value).toBe("+994 50 123 45 67"));
    await fireEvent.input(phone, { target: { value: "" } });
    await waitEnabled("Save");
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: expect.objectContaining({
          supplier_name: "PaperCo",
          supplier_phone: "",
        }),
      }),
    );
  });

  it("should clear an auto-filled supplier phone when the supplier name changes to a new value", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_suppliers") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "PaperCo"
          ? [{ id: 2, name: "PaperCo", contact_phone: "+994 50 123 45 67" }]
          : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(ItemModal, {
      props: { item: null, onclose: vi.fn(), onsaved: vi.fn() },
    });
    const supplier = screen.getByLabelText<HTMLInputElement>("Supplier");
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    await fireEvent.input(supplier, { target: { value: "PaperCo" } });
    await waitFor(() => expect(phone.value).toBe("+994 50 123 45 67"));
    await fireEvent.input(supplier, { target: { value: "NewCo" } });
    await waitFor(() => expect(phone.value).toBe(""));
    expect(supplier.value).toBe("NewCo");
  });
});

describe("IssueModal", () => {
  it("should use the shared category color for chips", async () => {
    const { unmount } = render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess: vi.fn() },
    });
    await waitFor(() => {
      const chip = document.querySelector(".category-chip") as HTMLElement | null;
      expect(chip?.getAttribute("style")).toContain(colorForName("Journals"));
    });
    unmount();
  });

  it("should submit single line issue and require recipient", async () => {
    const onsuccess = vi.fn();
    render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess },
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() => expect(screen.getByText("Recipient is required")).toBeTruthy());
    expect(onsuccess).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText("Recipient"), {
      target: { value: "Marketing" },
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("issue_items", {
        input: {
          lines: [{ item_id: 1, quantity: 1 }],
          recipient_name: "Marketing",
          recipient_position: "",
          recipient_phone: "",
          occurred_at: expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/),
          note: null,
        },
      }),
    );
    expect(onsuccess).toHaveBeenCalled();
  });

  it("should auto-fill recipient position and phone and submit them", async () => {
    invokeMock.mockImplementation(async (command) => {
      if (command === "search_recipients") {
        return [
          {
            id: 5,
            name: "Marketing",
            position: "Manager",
            contact_phone: "+994 55 987 65 43",
          },
        ];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    const onsuccess = vi.fn();
    render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess },
    });
    await fireEvent.input(screen.getByLabelText("Recipient"), {
      target: { value: "marketing" },
    });
    await waitFor(() =>
      expect(screen.getByLabelText<HTMLInputElement>("Position").value).toBe("Manager"),
    );
    expect(screen.getByLabelText<HTMLInputElement>("Phone").value).toBe("+994 55 987 65 43");
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("issue_items", {
        input: expect.objectContaining({
          recipient_name: "Marketing",
          recipient_position: "Manager",
          recipient_phone: "+994 55 987 65 43",
        }),
      }),
    );
  });

  it("should validate recipient phone and clear sends empty strings", async () => {
    render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess: vi.fn() },
    });
    await fireEvent.input(screen.getByLabelText("Recipient"), {
      target: { value: "Marketing" },
    });
    await fireEvent.input(screen.getByLabelText("Phone"), {
      target: { value: "123" },
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() => expect(screen.getByText("Invalid phone number")).toBeTruthy());
    await fireEvent.input(screen.getByLabelText("Phone"), { target: { value: "" } });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("issue_items", {
        input: expect.objectContaining({ recipient_phone: "" }),
      }),
    );
  });

  it("should not overwrite a manually edited position when a delayed exact match resolves", async () => {
    let resolveRecipients: (value: unknown) => void = () => {};
    const recipientsPromise = new Promise((resolve) => {
      resolveRecipients = resolve;
    });
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_recipients") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "Marketing" ? recipientsPromise : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess: vi.fn() },
    });
    const recipient = screen.getByLabelText<HTMLInputElement>("Recipient");
    const position = screen.getByLabelText<HTMLInputElement>("Position");
    const phone = screen.getByLabelText<HTMLInputElement>("Phone");
    await fireEvent.input(recipient, { target: { value: "Marketing" } });
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("search_recipients", { query: "Marketing" }),
    );
    await fireEvent.input(position, { target: { value: "Director" } });
    resolveRecipients([
      {
        id: 5,
        name: "Marketing",
        position: "Manager",
        contact_phone: "+994 55 987 65 43",
      },
    ]);
    await waitFor(() => expect(phone.value).toBe("+994 55 987 65 43"));
    expect(position.value).toBe("Director");
  });

  it("should clear auto-filled recipient metadata when the recipient name changes to a new value", async () => {
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_recipients") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "Marketing"
          ? [
              {
                id: 5,
                name: "Marketing",
                position: "Manager",
                contact_phone: "+994 55 987 65 43",
              },
            ]
          : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess: vi.fn() },
    });
    const recipient = screen.getByLabelText<HTMLInputElement>("Recipient");
    const position = screen.getByLabelText<HTMLInputElement>("Position");
    const phone = screen.getByLabelText<HTMLInputElement>("Phone");
    await fireEvent.input(recipient, { target: { value: "Marketing" } });
    await waitFor(() => expect(position.value).toBe("Manager"));
    expect(phone.value).toBe("+994 55 987 65 43");

    await fireEvent.input(recipient, { target: { value: "New Person" } });
    await waitFor(() => expect(position.value).toBe(""));
    expect(phone.value).toBe("");
    expect(recipient.value).toBe("New Person");
  });

  it("should show a visible error when a refreshed balance is below the line quantity", async () => {
    let issueAttempts = 0;
    invokeMock.mockImplementation(async (command) => {
      if (command === "issue_items") {
        issueAttempts += 1;
        if (issueAttempts === 1) {
          throw { code: "insufficient_stock", message: "Insufficient stock" };
        }
        return {};
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    const onrefresh = vi.fn();
    const { rerender } = render(IssueModal, {
      props: { items: [item], onclose: vi.fn(), onsuccess: vi.fn(), onrefresh },
    });
    const qty = screen.getByLabelText<HTMLInputElement>("A5 Journal Quantity");
    await fireEvent.input(qty, { target: { value: "3" } });
    await fireEvent.input(screen.getByLabelText("Recipient"), {
      target: { value: "Marketing" },
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() => expect(onrefresh).toHaveBeenCalled());
    expect(issueAttempts).toBe(1);

    await rerender({
      items: [{ ...item, current_balance: 1 }],
      onclose: vi.fn(),
      onsuccess: vi.fn(),
      onrefresh,
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(screen.getByText("Quantity exceeds available stock (1 pcs)")).toBeTruthy(),
    );
    expect(issueAttempts).toBe(1);

    await rerender({
      items: [{ ...item, current_balance: 0 }],
      onclose: vi.fn(),
      onsuccess: vi.fn(),
      onrefresh,
    });
    await waitEnabled("Issue");
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(screen.getByText("Quantity exceeds available stock (0 pcs)")).toBeTruthy(),
    );
    expect(issueAttempts).toBe(1);
  });
});

describe("ReplenishModal", () => {
  it("should keep the modal open when Escape closes the date popover", async () => {
    const onclose = vi.fn();
    render(ReplenishModal, {
      props: { item, onclose, onsuccess: vi.fn() },
    });
    const dateInput = screen.getByLabelText("Date");
    await fireEvent.click(screen.getByRole("button", { name: "Choose date" }));
    expect(screen.getAllByRole("dialog")).toHaveLength(2);
    await fireEvent.keyDown(dateInput, { key: "Escape" });
    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(onclose).not.toHaveBeenCalled();
  });

  it("should submit replenish payload with nullable supplier metadata", async () => {
    const onsuccess = vi.fn();
    render(ReplenishModal, {
      props: { item, onclose: vi.fn(), onsuccess },
    });
    await waitEnabled("Replenish");
    await fireEvent.click(screen.getByRole("button", { name: "Replenish" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("replenish_item", {
        input: {
          item_id: 1,
          quantity: 1,
          occurred_at: expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/),
          note: null,
          supplier_name: null,
          supplier_phone: null,
        },
      }),
    );
    expect(onsuccess).toHaveBeenCalled();
  });

  it("should prefill last supplier and send cleared phone as empty string", async () => {
    const supplied = {
      ...item,
      last_supplier_name: "PaperCo",
      last_supplier_phone: "+994 50 123 45 67",
    };
    render(ReplenishModal, {
      props: { item: supplied, onclose: vi.fn(), onsuccess: vi.fn() },
    });
    expect(screen.getByLabelText<HTMLInputElement>("Supplier").value).toBe("PaperCo");
    expect(screen.getByLabelText<HTMLInputElement>("Supplier phone").value).toBe(
      "+994 50 123 45 67",
    );
    await fireEvent.input(screen.getByLabelText("Supplier phone"), {
      target: { value: "" },
    });
    await waitEnabled("Replenish");
    await fireEvent.click(screen.getByRole("button", { name: "Replenish" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("replenish_item", {
        input: expect.objectContaining({
          supplier_name: "PaperCo",
          supplier_phone: "",
        }),
      }),
    );
  });

  it("should reject supplier phone without supplier name", async () => {
    render(ReplenishModal, {
      props: { item, onclose: vi.fn(), onsuccess: vi.fn() },
    });
    await fireEvent.input(screen.getByLabelText("Supplier phone"), {
      target: { value: "0501234567" },
    });
    await waitEnabled("Replenish");
    await fireEvent.click(screen.getByRole("button", { name: "Replenish" }));
    await waitFor(() =>
      expect(screen.getByText("Enter a supplier name before entering a supplier phone")).toBeTruthy(),
    );
  });

  it("should not overwrite a manually edited supplier phone when a delayed exact match resolves", async () => {
    let resolveSuppliers: (value: unknown) => void = () => {};
    const suppliersPromise = new Promise((resolve) => {
      resolveSuppliers = resolve;
    });
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_suppliers") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "PaperCo" ? suppliersPromise : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(ReplenishModal, {
      props: { item, onclose: vi.fn(), onsuccess: vi.fn() },
    });
    const supplier = screen.getByLabelText<HTMLInputElement>("Supplier");
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    await fireEvent.input(supplier, { target: { value: "PaperCo" } });
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("search_suppliers", { query: "PaperCo" }),
    );
    await fireEvent.input(phone, { target: { value: "0509998877" } });
    resolveSuppliers([
      { id: 2, name: "PaperCo", contact_phone: "+994 50 123 45 67" },
    ]);
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(phone.value).toBe("+994 50 999 88 77");
    expect(supplier.value).toBe("PaperCo");
  });

  it("should clear the prefilled last supplier phone on a new name and refill it when returning", async () => {
    const supplied = {
      ...item,
      last_supplier_name: "PaperCo",
      last_supplier_phone: "+994 50 123 45 67",
    };
    invokeMock.mockImplementation(async (command, args) => {
      if (command === "search_suppliers") {
        const query = (args as { query?: string } | undefined)?.query ?? "";
        return query === "PaperCo"
          ? [{ id: 2, name: "PaperCo", contact_phone: "+994 50 123 45 67" }]
          : [];
      }
      if (command.startsWith("search_")) {
        return [];
      }
      return {};
    });
    render(ReplenishModal, {
      props: { item: supplied, onclose: vi.fn(), onsuccess: vi.fn() },
    });
    const supplier = screen.getByLabelText<HTMLInputElement>("Supplier");
    const phone = screen.getByLabelText<HTMLInputElement>("Supplier phone");
    expect(supplier.value).toBe("PaperCo");
    expect(phone.value).toBe("+994 50 123 45 67");

    await fireEvent.input(supplier, { target: { value: "NewCo" } });
    await waitFor(() => expect(phone.value).toBe(""));
    expect(supplier.value).toBe("NewCo");

    await fireEvent.input(supplier, { target: { value: "PaperCo" } });
    await waitFor(() => expect(phone.value).toBe("+994 50 123 45 67"));
    expect(supplier.value).toBe("PaperCo");
  });
});
