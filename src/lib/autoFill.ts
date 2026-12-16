export interface AutoFillTracker {
  canFill(field: string, current: string): boolean;
  ownerOf(field: string): string | undefined;
  record(field: string, value: string, owner: string): void;
}

export function createAutoFillTracker(initial: Record<string, string> = {}): AutoFillTracker {
  const entries = new Map<string, { value: string; owner: string }>();
  for (const [field, value] of Object.entries(initial)) {
    entries.set(field, { value, owner: "initial" });
  }
  return {
    canFill(field, current) {
      return current === (entries.get(field)?.value ?? "");
    },
    ownerOf(field) {
      return entries.get(field)?.owner;
    },
    record(field, value, owner) {
      entries.set(field, { value, owner });
    },
  };
}
