import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import AutocompleteInput from "./AutocompleteInput.svelte";

afterEach(() => cleanup());

describe("AutocompleteInput", () => {
  it("should debounce, navigate and select suggestions", async () => {
    const fetchSuggestions = vi.fn(async (query: string) =>
      query ? ["Alpha", "Beta"] : [],
    );
    const { unmount } = render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 5, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.input(input, { target: { value: "a" } });
    expect(fetchSuggestions).not.toHaveBeenCalled();
    await waitFor(() => expect(screen.getByRole("listbox")).toBeTruthy());
    expect(input.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.keyDown(input, { key: "ArrowDown" });
    await fireEvent.keyDown(input, { key: "Enter" });
    await waitFor(() => expect(input.value).toBe("Beta"));
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(fetchSuggestions).toHaveBeenCalledWith("a");
    unmount();
  });

  it("should ignore stale responses", async () => {
    const resolvers: Record<string, (value: string[]) => void> = {};
    const fetchSuggestions = vi.fn(
      (query: string) =>
        new Promise<string[]>((resolve) => {
          resolvers[query] = resolve;
        }),
    );
    const { unmount } = render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 1, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.input(input, { target: { value: "first" } });
    await new Promise((r) => setTimeout(r, 15));
    await fireEvent.input(input, { target: { value: "second" } });
    await new Promise((r) => setTimeout(r, 15));
    resolvers.second(["Second"]);
    await waitFor(() => expect(screen.getByRole("option").textContent).toContain("Second"));
    resolvers.first(["First"]);
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.getByRole("option").textContent).toContain("Second");
    unmount();
  });

  it("should close on Escape and Tab and hide suggestions on error", async () => {
    const fetchSuggestions = vi.fn(async () => ["Alpha"]);
    const { unmount } = render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 1, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.input(input, { target: { value: "a" } });
    await waitFor(() => expect(screen.getByRole("listbox")).toBeTruthy());
    await fireEvent.keyDown(input, { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();
    fetchSuggestions.mockRejectedValueOnce(new Error("failed"));
    await fireEvent.input(input, { target: { value: "b" } });
    await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("failed"));
    expect(screen.queryByRole("listbox")).toBeNull();
    await fireEvent.input(input, { target: { value: "c" } });
    await waitFor(() => expect(screen.getByRole("listbox")).toBeTruthy());
    await fireEvent.keyDown(input, { key: "Tab" });
    expect(screen.queryByRole("listbox")).toBeNull();
    await fireEvent.input(input, { target: { value: "d" } });
    await waitFor(() => expect(screen.getByRole("listbox")).toBeTruthy());
    await fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("listbox")).toBeNull();
    unmount();
  });
});
