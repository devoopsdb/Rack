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
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(2));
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

  it("should open on click or focus with empty query and filter while typing", async () => {
    const fetchSuggestions = vi.fn(async (query: string) =>
      query ? ["Beta"] : ["Alpha", "Beta"],
    );
    render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 1, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.focus(input);
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(2));
    expect(fetchSuggestions).toHaveBeenCalledWith("");
    await fireEvent.input(input, { target: { value: "be" } });
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(1));
    expect(fetchSuggestions).toHaveBeenCalledWith("be");
    expect(screen.getByRole("option").textContent).toContain("Beta");
  });

  it("should report exact matches and selection metadata", async () => {
    const onSelect = vi.fn();
    const onExactMatchChange = vi.fn();
    const onPendingChange = vi.fn();
    const fetchOptions = vi.fn(async () => [
      {
        value: "A5 Journal",
        hint: "Journals",
        meta: { category: "Journals" },
      },
    ]);
    render(AutocompleteInput, {
      props: {
        fetchOptions,
        onSelect,
        onExactMatchChange,
        onPendingChange,
        debounceMs: 1,
        ariaLabel: "Item",
      },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Item");
    await fireEvent.input(input, { target: { value: "a5 journal" } });
    await waitFor(() =>
      expect(onExactMatchChange).toHaveBeenLastCalledWith(
        expect.objectContaining({ value: "A5 Journal" }),
      ),
    );
    await waitFor(() => expect(screen.getByRole("option")).toBeTruthy());
    expect(onPendingChange).toHaveBeenCalledWith(true);
    expect(onPendingChange).toHaveBeenLastCalledWith(false);
    await fireEvent.mouseDown(screen.getByRole("option"));
    expect(input.value).toBe("A5 Journal");
    expect(onSelect).toHaveBeenCalledWith(
      expect.objectContaining({ value: "A5 Journal" }),
    );
  });

  it("should allow free text and render empty state", async () => {
    const fetchSuggestions = vi.fn(async () => []);
    render(AutocompleteInput, {
      props: {
        fetchSuggestions,
        debounceMs: 1,
        ariaLabel: "Pick",
        emptyText: "No matches",
      },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.input(input, { target: { value: "new value" } });
    await waitFor(() => expect(screen.getByRole("status").textContent).toBe("No matches"));
    expect(input.value).toBe("new value");
  });

  it("should clear old options immediately and not choose them on Enter during debounce", async () => {
    const fetchSuggestions = vi.fn(async (query: string) =>
      query ? ["Beta"] : ["Alpha", "Beta"],
    );
    const { unmount } = render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 40, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.focus(input);
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(2));
    await fireEvent.input(input, { target: { value: "be" } });
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    await fireEvent.keyDown(input, { key: "Enter" });
    expect(input.value).toBe("be");
    unmount();
  });

  it("should discard a stale response resolving during debounce and keep pending for the latest query", async () => {
    const resolvers: Record<string, (value: string[]) => void> = {};
    const fetchSuggestions = vi.fn(
      (query: string) =>
        new Promise<string[]>((resolve) => {
          resolvers[query] = resolve;
        }),
    );
    const onExactMatchChange = vi.fn();
    const onPendingChange = vi.fn();
    const { unmount } = render(AutocompleteInput, {
      props: {
        fetchSuggestions,
        onExactMatchChange,
        onPendingChange,
        debounceMs: 40,
        ariaLabel: "Pick",
      },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.focus(input);
    expect(onPendingChange).toHaveBeenLastCalledWith(true);
    await fireEvent.input(input, { target: { value: "new" } });
    resolvers[""](["Old"]);
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(onExactMatchChange).not.toHaveBeenCalled();
    expect(onPendingChange).toHaveBeenLastCalledWith(true);
    unmount();
  });

  it("should discard a stale failure resolving during debounce", async () => {
    let rejectOld: (reason: unknown) => void = () => {};
    const fetchSuggestions = vi.fn((query: string) => {
      if (query === "") {
        return new Promise<string[]>((_, reject) => {
          rejectOld = reject;
        });
      }
      return new Promise<string[]>(() => {});
    });
    const onExactMatchChange = vi.fn();
    const onPendingChange = vi.fn();
    const { unmount } = render(AutocompleteInput, {
      props: {
        fetchSuggestions,
        onExactMatchChange,
        onPendingChange,
        debounceMs: 40,
        ariaLabel: "Pick",
      },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.focus(input);
    await fireEvent.input(input, { target: { value: "new" } });
    rejectOld(new Error("late failure"));
    await new Promise((resolve) => setTimeout(resolve, 5));
    expect(onExactMatchChange).not.toHaveBeenCalled();
    expect(onPendingChange).toHaveBeenLastCalledWith(true);
    expect(screen.queryByRole("alert")).toBeNull();
    unmount();
  });

  it("should cancel a pending debounce timer when destroyed", async () => {
    const fetchSuggestions = vi.fn(async () => ["Alpha"]);
    const { unmount } = render(AutocompleteInput, {
      props: { fetchSuggestions, debounceMs: 40, ariaLabel: "Pick" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Pick");
    await fireEvent.input(input, { target: { value: "abc" } });
    unmount();
    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(fetchSuggestions).not.toHaveBeenCalled();
  });
});
