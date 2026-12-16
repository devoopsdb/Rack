import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import PhoneInput from "./PhoneInput.svelte";
import { formatPhoneInput, normalizePhone } from "../phone";

afterEach(() => cleanup());

describe("phone utilities", () => {
  it.each([
    ["501234567", "+994 50 123 45 67"],
    ["0501234567", "+994 50 123 45 67"],
    ["994501234567", "+994 50 123 45 67"],
    ["+994501234567", "+994 50 123 45 67"],
    ["+994 (50) 123-45-67", "+994 50 123 45 67"],
  ])("should normalize %s", (input, expected) => {
    expect(normalizePhone(input)).toBe(expected);
  });

  it("should normalize empty and reject invalid numbers", () => {
    expect(normalizePhone("")).toBe("");
    expect(normalizePhone("   ")).toBe("");
    expect(normalizePhone("12345")).toBeNull();
    expect(normalizePhone("+994 50 123 45")).toBeNull();
    expect(normalizePhone("abc501234567")).toBeNull();
  });

  it("should format progressive input", () => {
    expect(formatPhoneInput("")).toBe("");
    expect(formatPhoneInput("50")).toBe("+994 50");
    expect(formatPhoneInput("50123")).toBe("+994 50 123");
    expect(formatPhoneInput("0501234567")).toBe("+994 50 123 45 67");
  });
});

describe("PhoneInput", () => {
  it("should format typed digits and clear", async () => {
    render(PhoneInput, { props: { label: "Phone", error: "" } });
    const input = screen.getByLabelText<HTMLInputElement>("Phone");
    await fireEvent.input(input, { target: { value: "0501234567" } });
    expect(input.value).toBe("+994 50 123 45 67");
    await fireEvent.input(input, { target: { value: "123" } });
    expect(input.value).toBe("+994 12 3");
    await fireEvent.input(input, { target: { value: "" } });
    expect(input.value).toBe("");
  });

  it("should remove rejected characters from the visible input", async () => {
    render(PhoneInput, { props: { label: "Phone", error: "" } });
    const input = screen.getByLabelText<HTMLInputElement>("Phone");
    await fireEvent.input(input, { target: { value: "a" } });
    expect(input.value).toBe("");
    await fireEvent.input(input, { target: { value: "0501234567" } });
    expect(input.value).toBe("+994 50 123 45 67");
    await fireEvent.input(input, { target: { value: "+994 50 123 45 67x" } });
    expect(input.value).toBe("+994 50 123 45 67");
  });

  it("should render error and invalid state", () => {
    render(PhoneInput, {
      props: { label: "Phone", error: "Invalid phone number" },
    });
    expect(screen.getByRole("alert").textContent).toBe("Invalid phone number");
    expect(
      screen.getByLabelText<HTMLInputElement>("Phone").getAttribute("aria-invalid"),
    ).toBe("true");
  });
});
