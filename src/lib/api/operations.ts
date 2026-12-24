import { call } from "./client";
import type {
  IssueInput,
  OperationFilter,
  OperationListResponse,
  OperationRecord,
  ReplenishInput,
} from "./types";

export function replenishItem(input: ReplenishInput): Promise<OperationRecord> {
  return call<OperationRecord>("replenish_item", { input });
}

export function issueItems(input: IssueInput): Promise<OperationRecord> {
  return call<OperationRecord>("issue_items", { input });
}

export function listOperations(filter: OperationFilter): Promise<OperationListResponse> {
  return call<OperationListResponse>("list_operations", { filter });
}

export function cancelOperation(id: number): Promise<null> {
  return call<null>("cancel_operation", { id });
}
