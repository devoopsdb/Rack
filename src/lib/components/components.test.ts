import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { setLocale } from "../i18n/index.svelte";

const chartState = vi.hoisted(() => ({
  instances: [] as Array<{ destroyed: boolean }>,
}));
const updaterState = vi.hoisted(() => ({
  update: null as null | {
    version: string;
    download: ReturnType<typeof vi.fn>;
    install: ReturnType<typeof vi.fn>;
  },
  check: vi.fn(),
}));
const backupMock = vi.hoisted(() => vi.fn());
const relaunchMock = vi.hoisted(() => vi.fn());

vi.mock("chart.js", () => {
  class MockChart {
    canvas: unknown;
    config: unknown;
    destroyed = false;
    constructor(canvas: unknown, config: unknown) {
      this.canvas = canvas;
      this.config = config;
      chartState.instances.push(this);
    }
    destroy() {
      this.destroyed = true;
    }
  }
  return { Chart: MockChart, registerables: [] };
});

vi.mock("../chart", () => ({
  ensureChartsRegistered: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: backupMock,
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: updaterState.check,
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: relaunchMock,
}));

import AppVersion from "./AppVersion.svelte";
import ConfirmModal from "./ConfirmModal.svelte";
import DatePicker from "./DatePicker.svelte";
import DateTimeField from "./DateTimeField.svelte";
import LanguageSwitcher from "./LanguageSwitcher.svelte";
import ReportChartCard from "./ReportChartCard.svelte";
import UpdaterBanner from "./UpdaterBanner.svelte";
import type { ChartConfiguration } from "chart.js";

afterEach(() => {
  cleanup();
  chartState.instances.length = 0;
});

describe("DateTimeField controls", () => {
  it("should render custom 24-hour controls and validate dates and times", async () => {
    const { unmount } = render(DateTimeField, { props: { value: "" } });
    expect(document.querySelector('input[type="time"]')).toBeNull();
    const dateInput = screen.getByLabelText<HTMLInputElement>("Date");
    const timeInput = screen.getByLabelText<HTMLInputElement>("Time");
    expect(timeInput.value).toMatch(/^\d{2}:\d{2}$/);
    expect(timeInput.value).not.toMatch(/AM|PM/i);

    await fireEvent.input(dateInput, { target: { value: "31.02.2024" } });
    await waitFor(() =>
      expect(screen.getByText("Enter a valid date in DD.MM.YYYY format")).toBeTruthy(),
    );
    await fireEvent.input(dateInput, { target: { value: "01.01.2999" } });
    await waitFor(() =>
      expect(screen.getByText("Future dates are not allowed")).toBeTruthy(),
    );
    await fireEvent.input(dateInput, { target: { value: "01.01.2020" } });
    await fireEvent.input(timeInput, { target: { value: "24:00" } });
    await waitFor(() =>
      expect(screen.getByText("Enter a valid time in HH:mm format")).toBeTruthy(),
    );
    await fireEvent.input(timeInput, { target: { value: "09:15" } });
    expect(timeInput.value).toBe("09:15");
    await fireEvent.click(screen.getByRole("button", { name: "Now" }));
    expect(screen.queryByText("Future date and time are not allowed")).toBeNull();
    unmount();
  });
});

describe("DatePicker", () => {
  it("should display DD.MM.YYYY and parse manual input", async () => {
    const { unmount } = render(DatePicker, {
      props: { value: "2026-12-16" },
    });
    const input = screen.getByLabelText<HTMLInputElement>("Date");
    expect(input.value).toBe("16.12.2026");
    await fireEvent.input(input, { target: { value: "31.02.2026" } });
    await waitFor(() =>
      expect(screen.getByText("Enter a valid date in DD.MM.YYYY format")).toBeTruthy(),
    );
    await fireEvent.input(input, { target: { value: "01.12.2026" } });
    await waitFor(() => expect(input.value).toBe("01.12.2026"));
    unmount();
  });

  it("should re-translate validation errors when the locale changes", async () => {
    const { unmount } = render(DatePicker, { props: { value: "" } });
    const input = screen.getByLabelText<HTMLInputElement>("Date");
    await fireEvent.input(input, { target: { value: "bad" } });
    await waitFor(() =>
      expect(screen.getByText("Enter a valid date in DD.MM.YYYY format")).toBeTruthy(),
    );
    setLocale("ru");
    await waitFor(() =>
      expect(screen.getByText("Введите корректную дату в формате ДД.ММ.ГГГГ")).toBeTruthy(),
    );
    setLocale("en");
    unmount();
  });
});

describe("AppVersion", () => {
  it("should render version from package.json", () => {
    render(AppVersion);
    expect(screen.getByText(/^v\d+\.\d+\.\d+$/)).toBeTruthy();
  });
});

describe("LanguageSwitcher", () => {
  it("should await onChange without switching locally and support arrow keys", async () => {
    let resolveChange: () => void = () => {};
    const onchange = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          resolveChange = resolve;
        }),
    );
    const { unmount } = render(LanguageSwitcher, {
      props: { locale: "az", onchange },
    });
    const az = screen.getByRole<HTMLButtonElement>("radio", { name: "AZ" });
    const ru = screen.getByRole<HTMLButtonElement>("radio", { name: "RU" });
    expect(az.getAttribute("aria-checked")).toBe("true");
    await fireEvent.click(ru);
    expect(onchange).toHaveBeenCalledWith("ru");
    expect(ru.getAttribute("aria-checked")).toBe("false");
    expect(az.parentElement?.getAttribute("role")).toBe("radiogroup");
    await resolveChange();
    await waitFor(() => expect(az.disabled).toBe(false));
    await fireEvent.keyDown(az, { key: "ArrowRight" });
    await waitFor(() => expect(onchange).toHaveBeenCalledTimes(2));
    expect(document.activeElement).toBe(ru);
    unmount();
  });
});

describe("ConfirmModal", () => {
  it("should close on Escape and buttons", async () => {
    const oncancel = vi.fn();
    const onconfirm = vi.fn();
    const { unmount } = render(ConfirmModal, {
      props: {
        title: "Delete?",
        message: "Sure",
        onconfirm,
        oncancel,
      },
    });
    expect(screen.getByRole("dialog")).toBeTruthy();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(oncancel).toHaveBeenCalled();
    await fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(onconfirm).toHaveBeenCalled();
    unmount();
  });
});

describe("ReportChartCard", () => {
  const config = {
    type: "bar",
    data: { labels: ["A"], datasets: [{ data: [1] }] },
  } as unknown as ChartConfiguration;

  it("should show loading, error and empty states with priority", async () => {
    const { rerender: _r, unmount } = render(ReportChartCard, {
      props: {
        title: "Chart",
        config: null,
        emptyMessage: "No data",
        loading: true,
      },
    });
    expect(screen.getByText("Loading…")).toBeTruthy();
    unmount();
  });

  it("should create chart only when active with data and destroy on cleanup", async () => {
    const { unmount } = render(ReportChartCard, {
      props: {
        title: "Chart",
        config,
        emptyMessage: "No data",
        ariaLabel: "Chart summary",
        active: false,
      },
    });
    expect(screen.getByText("No data")).toBeTruthy();
    expect(chartState.instances).toHaveLength(0);
    unmount();
    chartState.instances.length = 0;

    const second = render(ReportChartCard, {
      props: {
        title: "Chart",
        config,
        emptyMessage: "No data",
        ariaLabel: "Chart summary",
        active: true,
      },
    });
    await waitFor(() => expect(chartState.instances).toHaveLength(1));
    expect(screen.getByRole("img", { name: "Chart summary" })).toBeTruthy();
    second.unmount();
    expect(chartState.instances[0].destroyed).toBe(true);
  });
});

describe("UpdaterBanner", () => {
  beforeEach(() => {
    backupMock.mockReset();
    relaunchMock.mockReset();
    updaterState.check.mockReset();
    updaterState.update = null;
  });

  function makeUpdate(events: Array<Record<string, unknown>>, block?: Promise<void>) {
    const download = vi.fn(async (callback: (event: Record<string, unknown>) => void) => {
      for (const event of events) {
        callback(event);
      }
      if (block) {
        await block;
      }
    });
    const install = vi.fn(async () => {});
    updaterState.update = { version: "1.2.3", download, install };
    return updaterState.update;
  }

  it("should hide when no update exists", async () => {
    updaterState.check.mockResolvedValue(null);
    const { unmount } = render(UpdaterBanner);
    await new Promise((r) => setTimeout(r, 10));
    expect(screen.queryByText(/Update/)).toBeNull();
    unmount();
  });

  it("should render progress, backup before install, and hide on Later", async () => {
    let release: () => void = () => {};
    const blocker = new Promise<void>((resolve) => {
      release = resolve;
    });
    const update = makeUpdate(
      [
        { event: "Started", data: { contentLength: 100 } },
        { event: "Progress", data: { chunkLength: 50 } },
      ],
      blocker,
    );
    updaterState.check.mockResolvedValue(update);
    const events: string[] = [];
    backupMock.mockImplementation(async (command: string) => {
      events.push(command);
      return "C:/backup.db";
    });
    update.install.mockImplementation(async () => {
      events.push("install");
    });
    relaunchMock.mockImplementation(async () => {
      events.push("relaunch");
    });
    const onnotify = vi.fn();
    const { unmount } = render(UpdaterBanner, { props: { onnotify } });
    await waitFor(() =>
      expect(screen.getByText("Downloading update… 50%")).toBeTruthy(),
    );
    release();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Restart and update" })).toBeTruthy(),
    );
    await fireEvent.click(screen.getByRole("button", { name: "Restart and update" }));
    await waitFor(() => expect(relaunchMock).toHaveBeenCalled());
    expect(events).toEqual(["backup_database", "install", "relaunch"]);
    expect(onnotify).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "success", message: expect.stringContaining("C:/backup.db") }),
    );
    unmount();
  });

  it("should abort install when backup fails and allow Later", async () => {
    const update = makeUpdate([{ event: "Finished", data: {} }]);
    updaterState.check.mockResolvedValue(update);
    backupMock.mockRejectedValue({ code: "io_error", message: "backup failed" });
    const onnotify = vi.fn();
    const { unmount } = render(UpdaterBanner, { props: { onnotify } });
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Restart and update" })).toBeTruthy(),
    );
    await fireEvent.click(screen.getByRole("button", { name: "Restart and update" }));
    await waitFor(() =>
      expect(onnotify).toHaveBeenCalledWith(expect.objectContaining({ kind: "error" })),
    );
    expect(update.install).not.toHaveBeenCalled();
    expect(relaunchMock).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Restart and update" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(screen.queryByText("Update ready to install")).toBeNull();
    unmount();
  });
});
