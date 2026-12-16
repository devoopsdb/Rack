function pad(value: number): string {
  return String(value).padStart(2, "0");
}

export function toLocalIso(date: Date): string {
  return `${toLocalDateIso(date)}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function toLocalDateIso(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function todayIso(): string {
  return toLocalDateIso(new Date());
}

export function nowTimeHm(): string {
  const now = new Date();
  return `${pad(now.getHours())}:${pad(now.getMinutes())}`;
}

export function parseDisplayDate(display: string): string | null {
  const match = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(display.trim());
  if (!match) {
    return null;
  }
  const day = Number(match[1]);
  const month = Number(match[2]);
  const year = Number(match[3]);
  if (year < 1 || month < 1 || month > 12 || day < 1) {
    return null;
  }
  const date = new Date(year, month - 1, day);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return `${String(year).padStart(4, "0")}-${pad(month)}-${pad(day)}`;
}

export function isValidDateIso(value: string): boolean {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) {
    return false;
  }
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (year < 1 || month < 1 || month > 12 || day < 1) {
    return false;
  }
  const date = new Date(year, month - 1, day);
  return (
    date.getFullYear() === year &&
    date.getMonth() === month - 1 &&
    date.getDate() === day
  );
}

export function formatDisplayDate(iso: string): string {
  const datePart = iso.slice(0, 10);
  if (!isValidDateIso(datePart)) {
    return "";
  }
  const [year, month, day] = datePart.split("-");
  return `${day}.${month}.${year}`;
}

export function formatTimeHm(value: string): string {
  if (value.length >= 16 && value.includes("T")) {
    return value.slice(11, 16);
  }
  return value.slice(0, 5);
}

export function splitIssued(iso: string): { date: string; time: string } {
  return { date: formatDisplayDate(iso), time: formatTimeHm(iso) };
}

export function formatIssuedDisplay(iso: string): string {
  const { date, time } = splitIssued(iso);
  return date && time ? `${date} ${time}` : "";
}

export function maskTimeDigits(input: string): string {
  const digits = input.replace(/\D/g, "").slice(0, 4);
  if (digits.length <= 2) {
    return digits;
  }
  return `${digits.slice(0, 2)}:${digits.slice(2)}`;
}

export function parseTimeHm(input: string): string | null {
  const match = /^(\d{2}):(\d{2})$/.exec(input.trim());
  if (!match) {
    return null;
  }
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) {
    return null;
  }
  return `${pad(hours)}:${pad(minutes)}`;
}

export function combineDateTime(dateIso: string, timeHm: string): string | null {
  if (!isValidDateIso(dateIso)) {
    return null;
  }
  const time = parseTimeHm(timeHm);
  if (!time) {
    return null;
  }
  return `${dateIso}T${time}:00`;
}

export function isPastLocalIso(iso: string): boolean {
  const match = /^(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2}):(\d{2})$/.exec(iso);
  if (!match || !isValidDateIso(match[1])) {
    return false;
  }
  if (!parseTimeHm(`${match[2]}:${match[3]}`)) {
    return false;
  }
  return iso <= toLocalIso(new Date());
}

export function isValidLocalIso(iso: string): boolean {
  const match = /^(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2}):(\d{2})$/.exec(iso);
  if (!match || !isValidDateIso(match[1])) {
    return false;
  }
  return parseTimeHm(`${match[2]}:${match[3]}`) !== null && Number(match[4]) <= 59;
}

export function addDaysIso(dateIso: string, days: number): string {
  const [year, month, day] = dateIso.split("-").map(Number);
  const date = new Date(year, month - 1, day + days);
  return toLocalDateIso(date);
}
