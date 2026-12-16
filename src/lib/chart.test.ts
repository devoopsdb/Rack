import { describe, expect, it } from "vitest";
import { buildChartConfig, colorForName, CATEGORY_PALETTE } from "./chart";
import type { ReportPayload } from "./api/types";

function payload(overrides: Partial<ReportPayload> = {}): ReportPayload {
  return {
    kpi: {
      stock_on_hand: 10,
      received_units: 15,
      issued_units: 3,
      operation_count: 2,
      unique_recipients: 1,
      out_of_stock_items: 0,
    },
    top_issued: [
      { name: "A", category_name: "Journals", units: 3, operation_count: 1 },
      { name: "B", category_name: "Posters", units: 2, operation_count: 2 },
    ],
    top_received: [{ name: "A", category_name: "Journals", units: 10, operation_count: 1 }],
    top_recipients: [{ name: "Marketing", units: 3, operation_count: 1 }],
    stock_by_category: [
      { name: "Journals", units: 7, item_count: 1 },
      { name: "Empty", units: 0, item_count: 1 },
    ],
    dynamics_granularity: "day",
    dynamics: [
      { key: "2026-12-16", label: "16.12", received_units: 10, issued_units: 3 },
    ],
    weekday_activity: Array.from({ length: 7 }, (_, i) => ({ label: `D${i}`, units: i === 0 ? 3 : 0 })),
    hour_activity: Array.from({ length: 24 }, (_, i) => ({ label: String(i).padStart(2, "0"), units: i === 14 ? 3 : 0 })),
    ...overrides,
  };
}

describe("chart builders", () => {
  it("should map category names deterministically to the palette", () => {
    expect(CATEGORY_PALETTE).toContain(colorForName("Journals"));
    expect(colorForName("Journals")).toBe(colorForName("  journals "));
    expect(colorForName("IŞIQ")).toBe(colorForName("işiq"));
  });

  it("should build horizontal bars for top issued and switch metric without refetch", () => {
    const units = buildChartConfig("top_issued", payload(), { metric: "units" });
    const issues = buildChartConfig("top_issued", payload(), { metric: "issues" });
    expect(units?.type).toBe("bar");
    expect((units as { data: { datasets: { data: number[] }[] } }).data.datasets[0].data).toEqual([3, 2]);
    expect((issues as { data: { datasets: { data: number[] }[] } }).data.datasets[0].data).toEqual([1, 2]);
  });

  it("should slice top lists to ten and return null when empty", () => {
    const many = Array.from({ length: 12 }, (_, i) => ({
      name: `Item ${i}`,
      category_name: "Journals",
      units: 1,
      operation_count: 1,
    }));
    const config = buildChartConfig("top_issued", payload({ top_issued: many })) as {
      data: { labels: string[] };
    };
    expect(config.data.labels).toHaveLength(10);
    expect(buildChartConfig("top_issued", payload({ top_issued: [] }))).toBeNull();
    expect(buildChartConfig("top_received", payload({ top_received: [] }))).toBeNull();
    expect(buildChartConfig("top_recipients", payload({ top_recipients: [] }))).toBeNull();
  });

  it("should build doughnut for positive stock categories only", () => {
    const config = buildChartConfig("stock_by_category", payload()) as {
      type: string;
      data: { labels: string[]; datasets: { data: number[] }[] };
    };
    expect(config.type).toBe("doughnut");
    expect(config.data.labels).toEqual(["Journals"]);
    expect(config.data.datasets[0].data).toEqual([7]);
    expect(
      buildChartConfig("stock_by_category", payload({ stock_by_category: [] })),
    ).toBeNull();
  });

  it("should build dynamics line with received and issued labels", () => {
    const config = buildChartConfig("dynamics", payload(), {
      receivedLabel: "Received",
      issuedLabel: "Issued",
    }) as { type: string; data: { datasets: { label: string }[] } };
    expect(config.type).toBe("line");
    expect(config.data.datasets.map((d) => d.label)).toEqual(["Received", "Issued"]);
    const empty = payload({
      dynamics: [{ key: "k", label: "l", received_units: 0, issued_units: 0 }],
    });
    expect(buildChartConfig("dynamics", empty)).toBeNull();
  });

  it("should use integer ticks for quantity charts", () => {
    const issued = buildChartConfig("top_issued", payload()) as unknown as {
      options: { scales: { x: { ticks: { precision?: number } } } };
    };
    const activity = buildChartConfig("activity", payload()) as unknown as {
      options: { scales: { y: { ticks: { precision?: number } } } };
    };
    const dynamics = buildChartConfig("dynamics", payload()) as unknown as {
      options: { scales: { y: { ticks: { precision?: number } } } };
    };
    expect(issued.options.scales.x.ticks.precision).toBe(0);
    expect(activity.options.scales.y.ticks.precision).toBe(0);
    expect(dynamics.options.scales.y.ticks.precision).toBe(0);
  });

  it("should build weekday and hour activity and switch modes", () => {
    const weekday = buildChartConfig("activity", payload(), { activity: "weekday" }) as {
      data: { labels: string[] };
    };
    const hour = buildChartConfig("activity", payload(), { activity: "hour" }) as {
      data: { labels: string[] };
    };
    expect(weekday.data.labels).toHaveLength(7);
    expect(hour.data.labels).toHaveLength(24);
    const zero = payload({
      weekday_activity: Array.from({ length: 7 }, (_, i) => ({ label: `D${i}`, units: 0 })),
    });
    expect(buildChartConfig("activity", zero, { activity: "weekday" })).toBeNull();
  });

  it("should use supplied localized dataset labels without English defaults", () => {
    const labelsOf = (config: unknown) =>
      (config as { data: { datasets: Array<{ label?: string }> } }).data.datasets.map(
        (dataset) => dataset.label,
      );
    expect(
      labelsOf(
        buildChartConfig("top_issued", payload(), {
          metric: "units",
          unitsLabel: "Единицы",
          issuesLabel: "Выдачи",
        }),
      ),
    ).toEqual(["Единицы"]);
    expect(
      labelsOf(
        buildChartConfig("top_issued", payload(), {
          metric: "issues",
          unitsLabel: "Единицы",
          issuesLabel: "Выдачи",
        }),
      ),
    ).toEqual(["Выдачи"]);
    expect(
      labelsOf(buildChartConfig("top_received", payload(), { unitsLabel: "Единицы" })),
    ).toEqual(["Единицы"]);
    expect(
      labelsOf(
        buildChartConfig("top_recipients", payload(), {
          metric: "issues",
          unitsLabel: "Единицы",
          issuesLabel: "Выдачи",
        }),
      ),
    ).toEqual(["Выдачи"]);
    expect(
      labelsOf(
        buildChartConfig("activity", payload(), {
          activity: "weekday",
          unitsLabel: "Единицы",
        }),
      ),
    ).toEqual(["Единицы"]);
    expect(
      labelsOf(
        buildChartConfig("dynamics", payload(), {
          receivedLabel: "Поступления",
          issuedLabel: "Выдачи",
        }),
      ),
    ).toEqual(["Поступления", "Выдачи"]);
    const unlabeled = buildChartConfig("activity", payload(), { activity: "weekday" });
    expect(labelsOf(unlabeled)).not.toContain("units");
  });
});
