const PHONE_DIGITS = 9;

function nationalDigits(raw: string): string {
  let digits = raw.replace(/\D/g, "");
  if (digits.startsWith("994")) {
    digits = digits.slice(3);
  } else if (digits.startsWith("0")) {
    digits = digits.slice(1);
  }
  return digits.slice(0, PHONE_DIGITS);
}

export function formatPhoneInput(raw: string): string {
  const digits = nationalDigits(raw);
  if (!digits) {
    return "";
  }
  const groups: string[] = [];
  if (digits.length > 0) groups.push(digits.slice(0, 2));
  if (digits.length > 2) groups.push(digits.slice(2, 5));
  if (digits.length > 5) groups.push(digits.slice(5, 7));
  if (digits.length > 7) groups.push(digits.slice(7, 9));
  return `+994 ${groups.join(" ")}`.trimEnd();
}

export function normalizePhone(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return "";
  }
  const body = trimmed.startsWith("+") ? trimmed.slice(1) : trimmed;
  if (/[^0-9\s()-]/.test(body)) {
    return null;
  }
  const digits = body.replace(/\D/g, "");
  let national: string;
  if (digits.length === 9) {
    national = digits;
  } else if (digits.length === 10 && digits.startsWith("0")) {
    national = digits.slice(1);
  } else if (digits.length === 12 && digits.startsWith("994")) {
    national = digits.slice(3);
  } else {
    return null;
  }
  return `+994 ${national.slice(0, 2)} ${national.slice(2, 5)} ${national.slice(5, 7)} ${national.slice(7, 9)}`;
}
