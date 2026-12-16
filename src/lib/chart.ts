import {
  Chart,
  registerables,
  type ChartConfiguration,
  type ChartType,
  type ChartDataset,
} from "chart.js";
import type { ReportPayload } from "./api/types";
import { foldKey } from "./sort";

export const CATEGORY_PALETTE = [
  "#4F63E8",
  "#0E9F9A",
  "#E8A317",
  "#E85D75",
  "#8B5CF6",
  "#16A37B",
  "#2B9BD8",
  "#F0754B",
];

let registered = false;
export function ensureChartsRegistered(): void {
  if (registered) {
    return;
  }
  registered = true;
  Chart.register(...registerables);
}

export function colorForName(name: string): string {
  const key = foldKey(name);
  let hash = 0;
  for (let i = 0; i < key.length; i += 1) {
    hash = (hash * 31 + key.charCodeAt(i)) >>> 0;
  }
  return CATEGORY_PALETTE[hash % CATEGORY_PALETTE.length];
}

export type ReportChartKind =
  | "top_issued"
  | "top_received"
  | "top_recipients"
  | "stock_by_category"
  | "dynamics"
  | "activity";

export interface ChartBuildOptions {
  metric?: "units" | "issues";
  activity?: "weekday" | "hour";
  unitsLabel?: string;
  issuesLabel?: string;
  receivedLabel?: string;
  issuedLabel?: string;
}

const axisColor = "#6B7280";
const gridColor = "#E9EDF5";
const baseOptions = {
  responsive: true,
  maintainAspectRatio: false,
  animation: false as const,
  plugins: {
    legend: { display: false },
  },
};

function horizontalBar(
  labels: string[],
  data: number[],
  colors: string[],
  label: string,
): ChartConfiguration<"bar"> {
  return {
    type: "bar",
    data: {
      labels,
      datasets: [{ label, data, backgroundColor: colors, borderRadius: 6 }],
    },
    options: {
      ...baseOptions,
      indexAxis: "y",
      scales: {
        x: {
          beginAtZero: true,
          ticks: { color: axisColor, precision: 0 },
          grid: { color: gridColor },
        },
        y: {
          ticks: { color: axisColor },
          grid: { display: false },
        },
      },
    },
  };
}

export function buildChartConfig(
  kind: ReportChartKind,
  payload: ReportPayload,
  options: ChartBuildOptions = {},
): ChartConfiguration | null {
  const metric = options.metric ?? "units";
  const unitsLabel = options.unitsLabel ?? "";
  const issuesLabel = options.issuesLabel ?? "";
  const metricLabel = metric === "issues" ? issuesLabel : unitsLabel;
  if (kind === "top_issued" || kind === "top_received") {
    const rows = (kind === "top_issued" ? payload.top_issued : payload.top_received).slice(0, 10);
    if (rows.length === 0) {
      return null;
    }
    const values = rows.map((row) =>
      kind === "top_issued" && metric === "issues" ? row.operation_count : row.units,
    );
    const colors = rows.map((row) => colorForName(row.category_name));
    return horizontalBar(
      rows.map((row) => row.name),
      values,
      colors,
      metricLabel,
    );
  }
  if (kind === "top_recipients") {
    const rows = payload.top_recipients.slice(0, 10);
    if (rows.length === 0) {
      return null;
    }
    return horizontalBar(
      rows.map((row) => row.name),
      rows.map((row) => (metric === "issues" ? row.operation_count : row.units)),
      rows.map((row, index) => {
        void row;
        return CATEGORY_PALETTE[index % CATEGORY_PALETTE.length];
      }),
      metricLabel,
    );
  }
  if (kind === "stock_by_category") {
    const rows = payload.stock_by_category.filter((row) => row.units > 0);
    if (rows.length === 0) {
      return null;
    }
    const config: ChartConfiguration<"doughnut"> = {
      type: "doughnut",
      data: {
        labels: rows.map((row) => row.name),
        datasets: [
          {
            data: rows.map((row) => row.units),
            backgroundColor: rows.map((row) => colorForName(row.name)),
            borderColor: "#FFFFFF",
            borderWidth: 2,
          },
        ],
      },
      options: {
        ...baseOptions,
        cutout: "58%",
        plugins: {
          legend: { display: true, position: "bottom", labels: { color: axisColor } },
        },
      },
    };
    return config;
  }
  if (kind === "dynamics") {
    if (payload.dynamics.length === 0) {
      return null;
    }
    const total = payload.dynamics.reduce(
      (sum, point) => sum + point.received_units + point.issued_units,
      0,
    );
    if (total === 0) {
      return null;
    }
    const receivedLabel = options.receivedLabel ?? "";
    const issuedLabel = options.issuedLabel ?? "";
    return {
      type: "line",
      data: {
        labels: payload.dynamics.map((point) => point.label),
        datasets: [
          {
            label: receivedLabel,
            data: payload.dynamics.map((point) => point.received_units),
            borderColor: "#0E9F6E",
            backgroundColor: "rgba(14,159,110,0.12)",
            fill: true,
            tension: 0.35,
            pointRadius: 3,
          },
          {
            label: issuedLabel,
            data: payload.dynamics.map((point) => point.issued_units),
            borderColor: "#E5484D",
            backgroundColor: "rgba(229,72,77,0.12)",
            fill: true,
            tension: 0.35,
            pointRadius: 3,
          },
        ],
      },
      options: {
        ...baseOptions,
        plugins: {
          legend: {
            display: true,
            position: "bottom",
            labels: { color: axisColor, usePointStyle: true, boxWidth: 8, boxHeight: 8 },
          },
        },
        scales: {
          x: { ticks: { color: axisColor }, grid: { display: false } },
          y: {
            beginAtZero: true,
            ticks: { color: axisColor, precision: 0 },
            grid: { color: gridColor },
          },
        },
      },
    };
  }
  if (kind === "activity") {
    const points =
      options.activity === "hour" ? payload.hour_activity : payload.weekday_activity;
    if (points.length === 0 || points.every((point) => point.units === 0)) {
      return null;
    }
    return {
      type: "bar",
      data: {
        labels: points.map((point) => point.label),
        datasets: [
          {
            label: unitsLabel,
            data: points.map((point) => point.units),
            backgroundColor: points.map(
              (_, index) => CATEGORY_PALETTE[index % CATEGORY_PALETTE.length],
            ),
            borderRadius: 6,
          } as ChartDataset<"bar", number[]>,
        ],
      },
      options: {
        ...baseOptions,
        scales: {
          x: { ticks: { color: axisColor }, grid: { display: false } },
          y: {
            beginAtZero: true,
            ticks: { color: axisColor, precision: 0 },
            grid: { color: gridColor },
          },
        },
      },
    };
  }
  return null;
}

export type { ChartConfiguration, ChartType };
