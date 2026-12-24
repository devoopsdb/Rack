export const ICONS = {
  package:
    "M12 3 3 7.5v9L12 21l9-4.5v-9L12 3Zm0 0v18M3 7.5l9 4.5 9-4.5",
  plus: "M12 5v14M5 12h14",
  minus: "M5 12h14",
  search: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16Zm10 2-4.35-4.35",
  edit: "M4 20h4L20 8l-4-4L4 16v4Zm10-14 4 4",
  trash: "M4 7h16M9 7V4h6v3m-8 0 1 13h8l1-13M10 11v6M14 11v6",
  replenish: "M12 19V5m0 0-5 5m5-5 5 5",
  issue: "M12 5v14m0 0-5-5m5 5 5-5",
  inflow: "M4 12h14m0 0-5-5m5 5-5 5M20 4v16",
  outflow: "M4 12h14m0 0-5-5m5 5-5 5",
  box: "M4 7.5 12 3l8 4.5v9L12 21l-8-4.5v-9Zm0 0L12 12l8-4.5M12 12v9",
  chart: "M4 20V10M10 20V4M16 20v-7M22 20H2",
  book: "M4 5.5A2.5 2.5 0 0 1 6.5 3H20v16H6.5A2.5 2.5 0 0 0 4 21.5v-16Zm0 16A2.5 2.5 0 0 1 6.5 19H20M8 7h8M8 11h6",
  folder: "M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z",
  x: "M6 6l12 12M18 6 6 18",
  check: "m5 13 4 4L19 7",
  calendar:
    "M7 3v4M17 3v4M3.5 9.5h17M5 7h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2Z",
  clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-13v5l3 2",
  chevronDown: "m6 9 6 6 6-6",
  image:
    "M4 5h16v14H4V5Zm0 10 5-5 4 4 3-3 4 4M9 9.5a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
  filter: "M4 5h16l-6 7v6l-4 2v-8L4 5Z",
  close: "M6 6l12 12M18 6 6 18",
  refresh: "M20 11a8 8 0 1 0-2 6M20 4v7h-7",
  undo: "M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
  warning: "M12 4 3 20h18L12 4Zm0 6v5m0 3v.5",
  sparkle: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z",
  arrowLeft: "m14 6-6 6 6 6",
  arrowRight: "m10 6 6 6-6 6",
  user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8a7 7 0 0 1 14 0",
  tag: "M3 12V5a2 2 0 0 1 2-2h7l9 9-9 9-9-9Zm5-3h.5",
} as const;

export type IconName = keyof typeof ICONS;
