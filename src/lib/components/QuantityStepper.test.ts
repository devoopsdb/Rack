import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import QuantityStepper from "./QuantityStepper.svelte";

afterEach(() => cleanup());

describe("QuantityStepper", () => {
  it("should disable decrement at min and increment at max", async () => {
    const { unmount } = render(QuantityStepper, {
      props: { value: 0, min: 0, max: 2, label: "Qty", invalidMessage: "bad" },
    });
    expect(screen.getByLabelText<HTMLButtonElement>("Qty −").disabled).toBe(true);
    const plus = screen.getByLabelText<HTMLButtonElement>("Qty +");
    await fireEvent.click(plus);
    await fireEvent.click(plus);
    expect(screen.getByLabelText<HTMLInputElement>("Qty").value).toBe("2");
    expect(plus.disabled).toBe(true);
    await fireEvent.click(screen.getByLabelText("Qty −"));
    expect(screen.getByLabelText<HTMLInputElement>("Qty").value).toBe("1");
    unmount();
  });

  it("should commit typed values and show invalid input error", async () => {
    const { unmount } = render(QuantityStepper, {
      props: { value: 1, min: 0, max: 5, label: "Qty", invalidMessage: "bad value" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Qty");
    await fireEvent.input(input, { target: { value: "4" } });
    expect(input.value).toBe("4");
    expect(input.getAttribute("aria-invalid")).toBe("false");
    await fireEvent.input(input, { target: { value: "9" } });
    expect(screen.getByRole("alert").textContent).toBe("bad value");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    await fireEvent.input(input, { target: { value: "abc" } });
    expect(screen.getByRole("alert").textContent).toBe("bad value");
    unmount();
  });
});
