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
  invokeMock.mockResolvedValue({});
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
};

describe("ItemModal", () => {
  it("should focus the name field and switch the image action to Replace", async () => {
    vi.mocked(open).mockResolvedValueOnce("C:/tmp/pic.png");
    invokeMock.mockImplementation(async (command) => {
      if (command === "preview_image") {
        return "data:image/png;base64,AA==";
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
    expect(screen.getByRole("button", { name: "Remove image" })).toBeTruthy();
  });

  it("should submit create payload with default initial quantity", async () => {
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
    await fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("create_item", {
        input: {
          name: "A5 Journal",
          category_name: "Journals",
          initial_quantity: 1,
          image_source_path: null,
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
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() => expect(screen.getByText("Recipient is required")).toBeTruthy());
    expect(onsuccess).not.toHaveBeenCalled();

    await fireEvent.input(screen.getByLabelText("Recipient"), {
      target: { value: "Marketing" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Issue" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("issue_items", {
        input: {
          lines: [{ item_id: 1, quantity: 1 }],
          recipient_name: "Marketing",
          occurred_at: expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/),
          note: null,
        },
      }),
    );
    expect(onsuccess).toHaveBeenCalled();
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

  it("should submit replenish payload", async () => {
    const onsuccess = vi.fn();
    render(ReplenishModal, {
      props: { item, onclose: vi.fn(), onsuccess },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Replenish" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("replenish_item", {
        input: {
          item_id: 1,
          quantity: 1,
          occurred_at: expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/),
          note: null,
        },
      }),
    );
    expect(onsuccess).toHaveBeenCalled();
  });
});
