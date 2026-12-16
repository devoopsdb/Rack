import { call } from "./client";
import type {
  CreateItemInput,
  StockFilter,
  StockItem,
  StockListResponse,
  UpdateItemInput,
} from "./types";

export function listStock(filter: StockFilter): Promise<StockListResponse> {
  return call<StockListResponse>("list_stock", { filter });
}

export function createItem(input: CreateItemInput): Promise<StockItem> {
  return call<StockItem>("create_item", { input });
}

export function updateItem(id: number, input: UpdateItemInput): Promise<StockItem> {
  return call<StockItem>("update_item", { id, input });
}

export function deleteItem(id: number): Promise<null> {
  return call<null>("delete_item", { id });
}

export function previewImage(sourcePath: string): Promise<string> {
  return call<string>("preview_image", { sourcePath });
}
