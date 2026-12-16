import { call } from "./client";
import type { ExportResult, ReportDateRange, ReportPayload } from "./types";

export function getReport(range: ReportDateRange): Promise<ReportPayload> {
  return call<ReportPayload>("get_report", { range });
}

export function exportExcel(range: ReportDateRange, filePath: string): Promise<ExportResult> {
  return call<ExportResult>("export_excel", { range, filePath });
}
