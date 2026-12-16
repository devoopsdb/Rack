import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { call } from "./client";
import { searchItems, searchPositions } from "./dictionaries";
import { listStock } from "./stock";
import { previewImage } from "./stock";

describe("api client", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("should invoke command and return data", async () => {
    invokeMock.mockResolvedValue({ ok: true });
    await expect(call("test_cmd", { a: 1 })).resolves.toEqual({ ok: true });
    expect(invokeMock).toHaveBeenCalledWith("test_cmd", { a: 1 });
  });

  it("should normalize backend errors to Error(message)", async () => {
    invokeMock.mockRejectedValue({ code: "duplicate", message: "Already exists" });
    await expect(call("create_item", {})).rejects.toThrow("Already exists");
  });

  it("should normalize unknown errors to string error", async () => {
    invokeMock.mockRejectedValue("boom");
    await expect(call("create_item", {})).rejects.toThrow("boom");
    invokeMock.mockRejectedValue(42);
    await expect(call("create_item", {})).rejects.toThrow("42");
  });

  it("should map wrapper arguments with camelCase invoke keys", async () => {
    invokeMock.mockResolvedValue({ items: [], total: 0, summary: {} });
    await listStock({ status: "all", sort: "name_asc" });
    expect(invokeMock).toHaveBeenCalledWith("list_stock", {
      filter: { status: "all", sort: "name_asc" },
    });
    invokeMock.mockResolvedValue("data:image/png;base64,AA==");
    await previewImage("/tmp/a.png");
    expect(invokeMock).toHaveBeenCalledWith("preview_image", { sourcePath: "/tmp/a.png" });
    invokeMock.mockResolvedValue([]);
    await searchItems("a5");
    expect(invokeMock).toHaveBeenCalledWith("search_items", { query: "a5" });
    await searchPositions("man");
    expect(invokeMock).toHaveBeenCalledWith("search_positions", { query: "man" });
  });
});
